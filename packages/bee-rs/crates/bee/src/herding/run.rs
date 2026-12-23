// herding::run — `bee herding run` (herding-executor D1, D2, D5, D6, D9;
// docs/history/herding-executor/CONTEXT.md).
//
// The scope-A verb the whole feature exists to ship: start ONE bee-ignorant
// external agent (any herdr-supported kind) in a fresh pane, hand it a
// fully self-contained brief over the file mailbox (`super::mailbox`), wait
// on that mailbox with health-check liveness at zero token cost, and return
// one structured result.
//
//   1. Resolve `herding.agent_command` (D14, `super::wave::resolve_agent_command`
//      — the SAME split `bee herding wave` already uses) into (kind, args).
//   2. Split a pane off the ROOMIEST pane in the caller's tab (hps-12:
//      `herdr pane current --current` locates the caller, `herdr pane
//      layout` reads every pane's rect, then `herdr pane split … --cwd
//      <worktree>` targets the largest one — never always the caller's own,
//      which under fan-out just halves the same pane repeatedly). The width
//      guard (hps-13) checks the RESULTING CHILD, not the parent — a parent
//      only clears it when its split-off half would still be wide enough
//      for a worker to submit into. When no pane in the tab clears it, bee
//      asks herdr for a fresh tab and hands the worker its root pane
//      directly, unsplit, at full width — a refusal is the last resort, only
//      when that tab-create attempt itself fails. The split-then-start order
//      is the only one `spawn-proof.md` records herdr 0.8.0 accepting.
//   3. Start the agent into that pane (`herdr agent start … --pane …`),
//      handing it the rendered brief as its opening prompt. A start failure
//      closes the pane it just created (role-dispatch.md §8's own cleanup
//      rule) and refuses; nothing else touches herdr on that path.
//   4. Append the D9 dispatch.jsonl row and a wave-ledger row (the same
//      ledger `record-worker` writes into) so occupancy counts this worker.
//   5. Poll NATIVELY for completion (D5): `result-N.json` presence,
//      `log.txt` mtime, `herdr agent list` status — no LLM call anywhere on
//      this path. A stale heartbeat past `--idle-timeout` or the absolute
//      `--ceiling` (a hard cap regardless of activity) ends the wait.
//   6. Pane lifecycle (D6): a valid result closes the pane; a failure or a
//      timeout leaves it open as forensics; `--close-always` closes it on
//      every outcome.
//
// `--dry-run` stops after writing `job.json` and rendering the brief —
// nothing in `PaneTransport` is ever called on that path (proven below by handing
// dry-run execution a fake that panics if any of its methods fire).
//
// STRUCTURAL SPLIT, same shape `control_loop.rs` and `wave.rs` already use:
// every herdr-shaped operation lives behind the `PaneTransport` trait so a test
// drives the spawn sequence and the pane-lifecycle decision with a fake —
// no real `herdr` on PATH anywhere in this crate's test suite (D7's seam,
// "FakeBackend pattern" per the cell). The poll loop's own decision logic
// (`decide_poll`) and its driving loop (`run_poll_loop`) are pure/injected
// too, so the three timing rules — fresh heartbeat extends, a stale one
// times out, the ceiling caps regardless of activity — run as fast unit
// tests with no real sleep.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use serde_json::{Map, Value};

use super::mailbox::{self, BriefSpec, ExpertiseEntry, MailboxDissent, MailboxResult, MailboxStatus};
use super::claude_session::{self as cs, ClaudeCli, RealClaudeCli};
use super::paseo::{self, PaseoCli, PaseoSpec, PaseoState, RealPaseoCli};
use super::split_lock;
use super::tmux::{RealTmux, TmuxSettings};
use super::wave::{resolve_agent_command, WorkspaceTrust};
use super::TransportKind;
use super::wave_ledger::{self, WaveRow, WorkerRow};

const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 900; // 15 minutes of no heartbeat
const DEFAULT_CEILING_SECS: u64 = 21_600; // 6 hours, the busy-loop backstop
const POLL_INTERVAL: Duration = Duration::from_millis(200);
const WAIT_DEADLINE_GRACE_SECS: u64 = 30;

/// Case-insensitive substrings that signal a usage limit pause in a worker pane.
/// Extensible per agent kind in future iterations (D1).
const LIMIT_PATTERNS: &[&str] = &["hit your session limit", "usage limit"];

fn find_limit_match(pane_text: &str) -> Option<String> {
    for line in pane_text.lines() {
        let lower = line.to_lowercase();
        for pattern in LIMIT_PATTERNS {
            if lower.contains(&pattern.to_lowercase()) {
                return Some(line.trim().to_string());
            }
        }
    }
    None
}

/// Case-insensitive substrings for `find_prompt_diagnosis` — DIAGNOSIS-ONLY
/// (herding-prompt-stall D3/D5, cell hps-7): this table never decides
/// whether a wait keeps going, only what a wait that has ALREADY given up
/// says. It is checked nowhere near `decide_poll`; a false positive here
/// costs a slightly wrong sentence and nothing else, so it stays entirely
/// separate from `LIMIT_PATTERNS` (a genuine wait-changing signal) and from
/// herdr's own `blocked` classification (D3, checked live against herdr,
/// never guessed from raw pane text).
///
/// Tokens are kept SHORT on purpose. The live acceptance probe (D5) put
/// three concurrent `agy` runs into a genuinely untrusted workspace; all
/// three sat at Antigravity's "Do you trust this folder?" dialog while
/// `herdr agent list` reported the agent as `idle`, never `blocked` — the
/// stall bee had no name for. The SAME probe found that a worker pane split
/// three deep off the same parent renders at roughly EIGHT COLUMNS wide, and
/// `herdr pane read` returns that dialog CLIPPED to one short fragment per
/// line (`Do you t`, `Yes, I`, `No, ex`). A long needle like
/// "do you trust this folder" cannot match a capture that narrow — the tail
/// of every long line is exactly what clipping throws away. A short
/// confirmation cue that lives on ITS OWN line (a `(y/n)` hint, an arrow-key
/// nav footer, a selection caret) needs no clipping margin at all, so it
/// still lands inside a narrow capture even when the question text above it
/// does not.
const PROMPT_DIAGNOSIS_PATTERNS: &[&str] = &["y/n", "↑/↓", "❯"];

/// Scans `pane_text` for `PROMPT_DIAGNOSIS_PATTERNS` (case-insensitive,
/// mirroring `find_limit_match`'s own scan) or a line ending in `?` — both
/// common shapes for an unanswered interactive prompt. Returns the first
/// matching line, trimmed, or `None` on no match. Pure and diagnosis-only:
/// this function decides nothing about waiting, only what a give-up message
/// SAYS once a wait has already ended.
fn find_prompt_diagnosis(pane_text: &str) -> Option<String> {
    for line in pane_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.ends_with('?') {
            return Some(trimmed.to_string());
        }
        let lower = trimmed.to_lowercase();
        for pattern in PROMPT_DIAGNOSIS_PATTERNS {
            if lower.contains(&pattern.to_lowercase()) {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

// ═══════════════════════════════════════════════════════════════════════════
// CLI parsing
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug)]
pub(super) struct Options {
    task: String,
    cwd: PathBuf,
    job_id: String,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    close_always: bool,
    main_root: PathBuf,
    json: bool,
    dry_run: bool,
    /// `--continue <job-id>` (D3): reuse the EXISTING job mailbox instead of
    /// spawning a fresh pane. `job_id` above already carries the target id
    /// in this mode — `execute` branches on this flag alone.
    is_continue: bool,
    /// Ready-wait ceiling (herding-run-ready-wait D1): how long a fresh
    /// spawn waits for the started agent to report ready-for-input before
    /// the round-1 brief is sent. `agent start`'s own success can fire
    /// before the agent accepts input (live smoke smoke-agy-2: the brief
    /// landed above the boot banner and was lost), so the prompt waits for
    /// an observed ready status.
    ready_wait_secs: u64,
    /// `--agent <name>` (herd-registry D2): resolve the spawn command
    /// through the `herding.agents` registry by name instead of the
    /// default `herding.agent_command` split. `execute_continue` never
    /// reads this field — the pane already exists, so `--continue`
    /// ignores `--agent` by construction.
    agent: Option<String>,
    /// `--expertise <entries>` (worker-brief-expertise D1): dispatcher-picked
    /// knowledge and skill reference files with purpose and read-to guidance.
    expertise: Vec<ExpertiseEntry>,
    /// True when `--expertise` was explicitly passed on the command line.
    has_explicit_expertise: bool,
    /// `--nickname <name>` (herding-prompt-stall D4): the worker-facing
    /// identity recorded in the round's ack file. Falls back to `job_id`
    /// when the caller has no separate reservation identity for this run.
    nickname: String,
    /// `--cell-id <id>` (D4): the cell id this round belongs to, when the
    /// caller has one — carried into the ack schema the brief shows, never
    /// invented when absent.
    cell_id: Option<String>,
    feature: Option<String>,
    role: Option<String>,
    /// `--seat <name>` (pi-stage-dispatch D3): seat name of the detached run
    /// (e.g. `hat-facts-gaps`), written into the result-inbox marker and the
    /// JSON result envelope.
    seat: Option<String>,
    /// `--inbox-session <token>` (pi-result-mailbox D6): the orchestrator
    /// session this job's result should be delivered INTO, asynchronously,
    /// because nothing is synchronously waiting on it. Bee has no other way
    /// to know a run is detached — a shell that backgrounds this verb is
    /// invisible from in here — so the flag's PRESENCE is the detached fact,
    /// and it decides the delivery path structurally: a flag writes a pending
    /// marker for the session's drain, no flag writes none and the caller
    /// reads the result off this verb's own output. Never both.
    inbox_session: Option<String>,
    /// Environment variables forwarded into the worker pane (e.g. deploy
    /// authorization tokens).
    pane_env_passthrough: BTreeMap<String, String>,
    /// psd-12: the caller's own env carries `BEE_HERDING_WORKER=1` (the
    /// marker `pane_env` puts into every worker pane), so new workers stack
    /// under the caller inside the worker column (`resolve_split_parent`).
    /// Read once at parse, so tests build it explicitly and never inherit
    /// the harness pane's env.
    caller_is_worker: bool,
    /// `--no-pane` / `--runner no-pane`: run the worker as a direct child
    /// process instead of splitting a tmux pane (pnsd-2, D11).
    pub(crate) no_pane: bool,
    pub(crate) question_of: Option<String>,
    pub(crate) question_round: u32,
    pub(crate) allow_question: bool,
    pub(crate) read_only: bool,
    pub(crate) claude_session: Option<ClaudeSessionSpec>,
    dispatch_pane: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClaudeSessionSpec {
    pub(crate) model: String,
    pub(crate) effort: Option<String>,
}

fn absolute_path(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|cwd| cwd.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

fn resolve_task(task: Option<&str>, task_file: Option<&str>) -> Result<String, String> {
    resolve_task_with_stdin(task, task_file, super::read_stdin)
}

/// `resolve_task`'s real logic, with the stdin read injected (herding-tier
/// D4): `--task-file -` reads the whole task text from stdin via the SAME
/// `super::read_stdin` helper `bee herding wave` already uses for its
/// worker-specs read. A file path keeps reading from disk exactly as
/// before. Empty stdin refuses with the SAME message an empty `--task` and
/// a missing `--task`/`--task-file` both already produce — "empty" is
/// never a silently-accepted brief.
fn resolve_task_with_stdin(
    task: Option<&str>,
    task_file: Option<&str>,
    read_stdin: impl FnOnce() -> String,
) -> Result<String, String> {
    if let Some(t) = task
        && !t.is_empty() {
            return Ok(t.to_string());
        }
    if let Some(f) = task_file {
        if f == "-" {
            let text = read_stdin().trim_end_matches('\n').to_string();
            if text.is_empty() {
                return Err("--task or --task-file is required".to_string());
            }
            return Ok(text);
        }
        return std::fs::read_to_string(f)
            .map(|s| s.trim_end_matches('\n').to_string())
            .map_err(|e| format!("could not read --task-file {f}: {e}"));
    }
    Err("--task or --task-file is required".to_string())
}

pub(crate) fn parse_expertise(raw: &str) -> Result<Vec<ExpertiseEntry>, String> {
    let mut entries = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(" :: ").collect();
        if parts.len() != 3 || parts.iter().any(|s| s.trim().is_empty()) {
            return Err(format!(
                "malformed --expertise line (want '<path> :: <purpose> :: <read-to>'): {line}"
            ));
        }
        entries.push(ExpertiseEntry {
            path: parts[0].trim().to_string(),
            purpose: parts[1].trim().to_string(),
            read_to: parts[2].trim().to_string(),
        });
    }
    Ok(entries)
}

static JOB_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Allocate a collision-safe default job ID (D8).
///
/// Default job IDs are generated from milliseconds, process ID, and a
/// process-local atomic counter.
pub(crate) fn allocate_job_id() -> String {
    let millis = chrono::Utc::now().timestamp_millis();
    let pid = std::process::id();
    let counter = JOB_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("job-{millis}-{pid}-{counter}")
}

fn parse_options(flags: &[&str]) -> Result<Options, String> {
    let mut task: Option<&str> = None;
    let mut task_file: Option<&str> = None;
    let mut cwd: Option<&str> = None;
    let mut job_id: Option<&str> = None;
    let mut continue_job_id: Option<&str> = None;
    let mut idle_timeout_secs = DEFAULT_IDLE_TIMEOUT_SECS;
    let mut ceiling_secs = DEFAULT_CEILING_SECS;
    let mut close_always = false;
    let mut explicit_root: Option<&str> = None;
    let mut json = false;
    let mut dry_run = false;
    let mut agent: Option<&str> = None;
    let mut expertise_raw: Option<&str> = None;
    let mut nickname: Option<&str> = None;
    let mut cell_id: Option<&str> = None;
    let mut feature: Option<&str> = None;
    let mut role: Option<&str> = None;
    let mut seat: Option<&str> = None;
    let mut inbox_session: Option<&str> = None;
    let mut no_pane = false;
    let mut question_of: Option<&str> = None;
    let mut question_round: u32 = 0;
    let mut allow_question = true;
    let mut read_only = false;
    let mut session_model: Option<&str> = None;
    let mut session_effort: Option<&str> = None;
    let mut dispatch_pane: Option<&str> = None;
    let mut i = 0usize;
    while i < flags.len() {
        match flags[i] {
            "--dispatch-pane" => {
                dispatch_pane = flags.get(i + 1).copied();
                i += 2;
            }
            "--session-model" => {
                session_model = flags.get(i + 1).copied();
                i += 2;
            }
            "--session-effort" => {
                session_effort = flags.get(i + 1).copied();
                i += 2;
            }
            "--agent" => {
                agent = flags.get(i + 1).copied();
                i += 2;
            }
            "--task" => {
                task = flags.get(i + 1).copied();
                i += 2;
            }
            "--task-file" => {
                task_file = flags.get(i + 1).copied();
                i += 2;
            }
            "--cwd" => {
                cwd = flags.get(i + 1).copied();
                i += 2;
            }
            "--job-id" => {
                job_id = flags.get(i + 1).copied();
                i += 2;
            }
            "--continue" => {
                continue_job_id = flags.get(i + 1).copied();
                i += 2;
            }
            "--idle-timeout" => {
                if let Some(n) = flags.get(i + 1).and_then(|s| s.parse().ok()) {
                    idle_timeout_secs = n;
                }
                i += 2;
            }
            "--ceiling" => {
                if let Some(n) = flags.get(i + 1).and_then(|s| s.parse().ok()) {
                    ceiling_secs = n;
                }
                i += 2;
            }
            "--close-always" => {
                close_always = true;
                i += 1;
            }
            "--main-root" => {
                explicit_root = flags.get(i + 1).copied();
                i += 2;
            }
            "--json" => {
                json = true;
                i += 1;
            }
            "--dry-run" => {
                dry_run = true;
                i += 1;
            }
            "--expertise" => {
                expertise_raw = flags.get(i + 1).copied();
                i += 2;
            }
            "--nickname" => {
                nickname = flags.get(i + 1).copied();
                i += 2;
            }
            "--cell-id" => {
                cell_id = flags.get(i + 1).copied();
                i += 2;
            }
            "--feature" => {
                feature = flags.get(i + 1).copied();
                i += 2;
            }
            "--role" => {
                role = flags.get(i + 1).copied();
                i += 2;
            }
            "--seat" => {
                seat = flags.get(i + 1).copied();
                i += 2;
            }
            "--inbox-session" => {
                inbox_session = flags.get(i + 1).copied();
                i += 2;
            }
            "--no-pane" => {
                no_pane = true;
                i += 1;
            }
            "--runner" => {
                if let Some(r) = flags.get(i + 1)
                    && (*r == "no-pane" || *r == "child" || *r == "process") {
                        no_pane = true;
                    }
                i += 2;
            }
            "--question-of" => {
                question_of = flags.get(i + 1).copied();
                i += 2;
            }
            "--question-round" => {
                if let Some(n) = flags.get(i + 1).and_then(|s| s.parse().ok()) {
                    question_round = n;
                }
                i += 2;
            }
            "--no-question" => {
                allow_question = false;
                i += 1;
            }
            "--read-only" => {
                read_only = true;
                i += 1;
            }
            _ => i += 1,
        }
    }

    let claude_session = match (session_model.map(str::trim).filter(|m| !m.is_empty()), session_effort) {
        (None, None) => None,
        (None, Some(_)) => return Err("--session-effort needs --session-model".to_string()),
        (Some(model), effort) => {
            if agent.is_some() || no_pane || continue_job_id.is_some() {
                return Err(
                    "--session-model starts a Claude Code session and cannot be combined with --agent, --no-pane or --continue"
                        .to_string(),
                );
            }
            if let Some(e) = effort
                && !super::claude_session::EFFORTS.contains(&e) {
                    return Err(format!(
                        "--session-effort \"{e}\" is not one of {}",
                        super::claude_session::EFFORTS.join(", ")
                    ));
                }
            Some(ClaudeSessionSpec { model: model.to_string(), effort: effort.map(str::to_string) })
        }
    };

    let task_text = resolve_task(task, task_file)?;
    let main_root = super::resolve_main_root(explicit_root).ok_or_else(|| {
        "could not resolve the MAIN checkout root (no --main-root given and `git rev-parse \
         --git-common-dir` failed)"
            .to_string()
    })?;
    let cwd_path = match cwd {
        Some(c) => absolute_path(Path::new(c)),
        None => std::env::current_dir()
            .map_err(|e| format!("could not resolve the current directory: {e}"))?,
    };
    let (job_id, is_continue) = match continue_job_id {
        Some(id) => (id.to_string(), true),
        None => (
            job_id.map(str::to_string).unwrap_or_else(allocate_job_id),
            false,
        ),
    };
    let (expertise, has_explicit_expertise) = match expertise_raw {
        Some(raw) => (parse_expertise(raw)?, true),
        None => (Vec::new(), false),
    };

    let nickname = nickname.map(str::to_string).unwrap_or_else(|| job_id.clone());
    let feature = resolve_job_feature(&main_root, feature, cell_id);

    Ok(Options {
        task: task_text,
        cwd: cwd_path,
        job_id,
        idle_timeout_secs,
        ceiling_secs,
        close_always,
        main_root,
        json,
        dry_run,
        is_continue,
        ready_wait_secs: 60,
        agent: agent.map(str::to_string),
        expertise,
        has_explicit_expertise,
        caller_is_worker: std::env::var("BEE_HERDING_WORKER").as_deref() == Ok("1"),
        nickname,
        cell_id: cell_id.map(str::to_string),
        feature,
        role: role.map(str::trim).filter(|r| !r.is_empty()).map(str::to_string),
        seat: seat.map(str::to_string),
        inbox_session: inbox_session.map(str::to_string),
        pane_env_passthrough: resolve_pane_env_passthrough_from(|k| std::env::var(k).ok()),
        no_pane,
        question_of: question_of.map(str::to_string),
        question_round,
        allow_question,
        read_only,
        claude_session,
        dispatch_pane: dispatch_pane.map(str::to_string),
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// the PaneTransport seam — every herdr-shaped operation, real or faked
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Liveness {
    Alive { pid: u32 },
    Absent,
    Unknown,
}

/// One entry of `herdr pane layout`'s `panes` array — an id and its
/// character-cell rect. hps-12: the split-parent choice is a pure function
/// over a `Vec` of these, never over a live herdr call.
///
/// `x`/`y` are the rect's ORIGIN — the top-left character cell of the pane
/// inside its tab. The split-parent rule never reads them (it is pure over
/// area), but the cockpit roles do: "the chat pane is the one with the
/// smallest `x`, ties on smallest `y`, excluding your own pane"
/// (`skills/bee-herding/references/role-dispatch.md` §3, `role-merge.md`
/// §2). Without an origin that sentence is unanswerable, which is why the
/// rect is carried whole rather than as a bare size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PaneGeom {
    pub(crate) pane_id: String,
    pub(crate) x: u64,
    pub(crate) y: u64,
    pub(crate) width: u64,
    pub(crate) height: u64,
}

/// Every herdr operation `bee herding run` needs, isolated behind a trait so
/// tests inject a fake instead of a real `herdr` on PATH (D7's seam, no
/// process anywhere in this crate's test suite). `RealHerdr` below is the
/// only production implementer.
///
/// The split lock (`split_lock::acquire`) sits OUTSIDE this trait, so D2's
/// spawn serialization is transport-neutral and every implementer inherits it.
pub(crate) trait PaneTransport {
    /// `herdr pane current --current` — the caller's OWN pane id, the pane
    /// this verb splits from.
    fn pane_current(&self) -> Result<String, String>;
    /// `herdr pane layout --pane <id>` — geometry for EVERY pane in the
    /// caller's OWN tab, not just `pane_id`: the split-parent choice, the
    /// direction and the ratio (herding-split-serialize D2) all read it
    /// from the same list. `None` on any trouble (herdr missing,
    /// unparseable body) — the caller falls back to its own pane rather
    /// than failing the whole run over a geometry read.
    fn pane_layout(&self, pane_id: &str) -> Option<Vec<PaneGeom>>;
    /// `herdr pane split <id> --direction <dir> --ratio <r> --cwd <cwd>
    /// --no-focus` — returns the newly split pane's id. `ratio` is the
    /// share the PARENT KEEPS (measured live, `first_split_geometry`), so
    /// D2's one-third worker column travels as a ratio ABOVE 0.5.
    fn pane_split(&self, pane_id: &str, direction: &str, ratio: f64, cwd: &Path) -> Result<String, String>;
    /// `herdr tab create --workspace <ws> --cwd <cwd> --label <label>
    /// --no-focus` (hps-13): the new-tab fallback for a caller's tab with no pane roomy
    /// enough to split into a usable child — the worker gets a FRESH tab's
    /// root pane directly, unsplit, so it starts at full width instead of a
    /// sliver. Returns the new root pane's id. Never passes `--focus`
    /// (mirrors `pane_split`'s own `--no-focus`): a worker must never steal
    /// the human's focus.
    fn tab_create(&self, workspace: &str, cwd: &Path, label: &str) -> Result<String, String>;
    /// `herdr pane run <pane_id> <command>` (D4) — runs ONE shell line in
    /// the pane and returns; used ONLY to send the `export K='v' …` line a
    /// per-agent-env registry entry carries, AFTER the pane split and
    /// BEFORE `agent_start` (never after — the agent's own process must
    /// inherit the exported vars from its spawning shell). Unlike
    /// `agent_start`'s `agent_pane_busy` retry, this call carries no
    /// special busy-shell tolerance: `pane run` types text into whatever
    /// shell is there, it does not gate on "is this shell available for an
    /// agent" the way `agent start` does, so there is no reported busy
    /// error shape to retry on.
    fn pane_run(&self, pane_id: &str, command: &str) -> Result<(), String>;
    /// `herdr agent start <job_id> --kind <kind> --pane <pane_id> --timeout
    /// 60000 -- <args…>` — the split pane IS the agent's pane
    /// (spawn-proof.md), never a second one. The brief is NEVER an argv
    /// token here: a multi-line brief cannot be encoded for the target
    /// shell (live smoke smoke-agy-1, herdr `invalid_agent_argument`) — it
    /// travels through `agent_prompt` after the start succeeds
    /// (herding-run-prompt-delivery D1).
    fn agent_start(
        &self,
        job_id: &str,
        kind: &str,
        pane_id: &str,
        args: &[String],
    ) -> Result<(), String>;
    /// `herdr agent list`'s `agent_status` for `job_id`, or `None` on any
    /// trouble (herdr missing, the target absent, an unparseable body) —
    /// never a "safe" guess (Ordering Invariant 4's rule, mirrored from
    /// `fleet::backend::herdr`): an unverifiable status never counts as a
    /// heartbeat.
    fn agent_status(&self, job_id: &str) -> Option<String>;
    /// `herdr pane close <id>` — best-effort; a failure here is reported,
    /// never allowed to hide the run's own result.
    fn pane_close(&self, pane_id: &str) -> Result<(), String>;
    /// `herdr pane send-keys <id> <key>` — sends a named key (such as `esc`
    /// for Escape) to the pane.
    fn pane_send_key(&self, pane_id: &str, key: &str) -> Result<(), String>;
    /// `herdr agent prompt <job_id> <prompt> --wait --until <state>
    /// --timeout <ms>` (D3 `--continue`; herding-prompt-stall D1) — sends
    /// the round N+1 brief (or the initial pointer) to an ALREADY-RUNNING
    /// agent, never `agent start` (that would spawn a second agent instead
    /// of continuing this one). `--wait` is herdr's own atomic
    /// submit-and-observe: a prompt sent from a non-`working` state that
    /// produces no observed lifecycle change within `timeout_ms` comes back
    /// `agent_prompt_stalled` (`is_agent_prompt_stalled`) instead of herdr
    /// waiting indefinitely. A stall no longer ends the run outright (D6,
    /// hps-14): `deliver_pointer` folds it into the same bounded resend the
    /// ready-with-no-ack path already uses, rather than treating a booting
    /// TUI's first miss as final.
    fn agent_prompt(&self, job_id: &str, prompt: &str, until: &str, timeout_ms: u64) -> Result<(), String>;
    /// `herdr agent wait <job_id> --until idle --until done --timeout <ms>`
    /// (herding-prompt-stall D2) — herdr's own settle-aware wait: blocks
    /// herdr-side up to `timeout_ms` for the agent to settle into `idle`,
    /// `done`, or `blocked`, then returns whatever it observed. `None` on
    /// any trouble (herdr missing, an unparseable body, no settle inside
    /// the window) — same fail-safe shape as `agent_status`: an
    /// unverifiable status never counts as a ready or heartbeat signal.
    fn agent_wait(&self, job_id: &str, timeout_ms: u64) -> Option<String>;
    /// `herdr pane list`, membership-tested against `pane_id` — the D3
    /// `--continue` "is the pane gone" check. Unlike `pane_layout` (which
    /// fails open to the caller's own pane on ANY trouble), this fails
    /// CLOSED: herdr missing, a non-zero exit, or an unparseable body all
    /// read as "not alive" — `--continue` refuses rather than prompting a
    /// pane it cannot confirm still exists.
    fn pane_alive(&self, pane_id: &str) -> bool;
    /// `herdr pane read <pane_id>` — raw stdout of the pane capture, or
    /// error if herdr failed.
    fn pane_read(&self, pane_id: &str) -> Result<String, String>;
    /// `herdr pane process-info --pane <id>` (D1/D2) — liveness of the agent
    /// process inside the pane. Fails OPEN to `Unknown` on any trouble.
    fn process_info(&self, pane_id: &str) -> Liveness;
    /// The transport's own name, as `herding.transport` spells it
    /// (tmux-herding-transport D1) — carried into `--dry-run`'s JSON so a
    /// caller can see WHICH multiplexer the run would have reached for
    /// without spawning anything. Defaults to `"herdr"`, so every
    /// herdr-shaped implementer (including the test fakes) inherits the
    /// pre-tmux answer and only `RealTmux` overrides it.
    fn name(&self) -> &'static str {
        "herdr"
    }
}

/// The herdr transport. `pub(crate)` (with `call`) because the cockpit's
/// pane verbs implement their own `CockpitTransport` for it in
/// `pane_verbs.rs` — a crate trait for a crate type may be implemented in
/// any module of the crate, and reusing this spawn-and-decode helper is
/// what keeps the two modules' herdr calls from drifting.
pub(crate) struct RealHerdr;

impl RealHerdr {
    pub(crate) fn call(&self, args: &[&str]) -> Result<Value, String> {
        let out = Command::new("herdr")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("could not spawn herdr: {e}"))?;
        if !out.status.success() {
            let code = out.status.code().map_or_else(|| "unknown".to_string(), |c| c.to_string());
            return Err(format!(
                "herdr {} exited {code}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        parse_herdr_body(&args.join(" "), &out.stdout)
    }
}

/// The JSON-decode half of `RealHerdr::call`, split out so a test can drive
/// it with a captured reply body and no spawned process.
fn parse_herdr_body(args_desc: &str, stdout: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(stdout).map_err(|_| {
        format!("herdr {args_desc} returned a body that was not valid JSON: {}", String::from_utf8_lossy(stdout))
    })
}

/// `agent_wait`'s extraction, pure: herdr's `agent wait` reply nests the
/// status one level deeper than `agent_status`'s `agent list` reply —
/// `result.agent.agent_status`, not `result.agent_status` — captured live
/// from `herdr agent wait <job> --until idle --until done --timeout <ms>`.
/// Split out so a test can feed the captured reply straight through the
/// same extraction the impl uses.
fn extract_agent_wait_status(v: &Value) -> Option<String> {
    v.get("result")?.get("agent")?.get("agent_status").and_then(Value::as_str).map(str::to_string)
}

/// `pane_layout`'s extraction, pure: herdr's `pane layout` reply nests the
/// full-tab pane array under `result.layout.panes` — captured live from
/// `herdr pane layout --pane w4:p4` against a clean tab: `{"result":
/// {"layout":{"tab_id":"w4:t4","panes":[{"pane_id":"w4:p4","rect":
/// {"height":43,"width":120,"x":36,"y":1}}],"splits":[]}}}`. With siblings
/// present, `panes` holds one entry per pane in the tab. A malformed entry
/// is dropped rather than failing the whole parse; a missing `panes` array
/// (or an unreadable body) is `None`, same fail-open shape as
/// `agent_status`. Split out so a test can feed the captured reply straight
/// through the same extraction the impl uses.
fn extract_pane_layout(v: &Value) -> Option<Vec<PaneGeom>> {
    let panes = v.get("result")?.get("layout")?.get("panes")?.as_array()?;
    Some(
        panes
            .iter()
            .filter_map(|p| {
                let pane_id = p.get("pane_id")?.as_str()?.to_string();
                let rect = p.get("rect")?;
                let width = rect.get("width")?.as_u64()?;
                let height = rect.get("height")?.as_u64()?;
                // The origin is READ but never REQUIRED: a herdr whose rect
                // omits `x`/`y` still yields a usable row for the
                // split-parent rule (pure over area), so a missing origin
                // reads as 0 rather than dropping the pane. Width and height
                // keep their `?` — a row with no size is genuinely useless.
                let x = rect.get("x").and_then(Value::as_u64).unwrap_or(0);
                let y = rect.get("y").and_then(Value::as_u64).unwrap_or(0);
                Some(PaneGeom { pane_id, x, y, width, height })
            })
            .collect(),
    )
}

/// `tab_create`'s extraction, pure: herdr's `tab create` reply nests the new
/// root pane under `result.root_pane.pane_id` — captured live from `herdr
/// tab create --workspace w4 --cwd <path> --label bee-probe`, trimmed:
/// `{"id":"cli:tab:create","result":{"root_pane":{"pane_id":"w4:p31","cwd":
/// "<path>","tab_id":"w4:tE","workspace_id":"w4"},"tab":{...}}}`. Split out
/// so a test can feed the captured reply straight through the same
/// extraction the impl uses.
fn extract_tab_create_root_pane(v: &Value) -> Option<String> {
    v.get("result")?.get("root_pane")?.get("pane_id")?.as_str().map(str::to_string)
}

/// `tab_create`'s argv, pure: the fresh tab is created UNFOCUSED
/// (`--no-focus`, exactly as `pane_split` passes it) — a worker's new tab
/// must never pull the human's focus away from the pane they are working
/// in. Split out so a test can pin the flag with no spawned process.
fn tab_create_argv<'a>(workspace: &'a str, cwd: &'a str, label: &'a str) -> [&'a str; 9] {
    ["tab", "create", "--workspace", workspace, "--cwd", cwd, "--label", label, "--no-focus"]
}

/// `pane_send_key`'s argv, pure: herdr accepts `esc` as the canonical Escape
/// key name (`herdr pane send-keys <pane_id> <key>`). Split out so a test can
/// pin the argv shape with no spawned process.
fn pane_send_key_argv<'a>(pane_id: &'a str, key: &'a str) -> [&'a str; 4] {
    ["pane", "send-keys", pane_id, key]
}

impl PaneTransport for RealHerdr {
    fn pane_current(&self) -> Result<String, String> {
        let v = self.call(&["pane", "current", "--current"])?;
        v.get("result")
            .and_then(|r| r.get("pane"))
            .and_then(|p| p.get("pane_id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "herdr pane current --current: missing result.pane.pane_id".to_string())
    }

    fn pane_layout(&self, pane_id: &str) -> Option<Vec<PaneGeom>> {
        let v = self.call(&["pane", "layout", "--pane", pane_id]).ok()?;
        extract_pane_layout(&v)
    }

    fn pane_split(&self, pane_id: &str, direction: &str, ratio: f64, cwd: &Path) -> Result<String, String> {
        let cwd_str = cwd.display().to_string();
        let ratio_str = ratio.to_string();
        let v = self.call(&[
            "pane", "split", pane_id, "--direction", direction, "--ratio", &ratio_str, "--cwd", &cwd_str,
            "--no-focus",
        ])?;
        v.get("result")
            .and_then(|r| r.get("pane"))
            .and_then(|p| p.get("pane_id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| "herdr pane split: missing result.pane.pane_id".to_string())
    }

    fn tab_create(&self, workspace: &str, cwd: &Path, label: &str) -> Result<String, String> {
        let cwd_str = cwd.display().to_string();
        let v = self.call(&tab_create_argv(workspace, &cwd_str, label))?;
        extract_tab_create_root_pane(&v)
            .ok_or_else(|| "herdr tab create: missing result.root_pane.pane_id".to_string())
    }

    fn pane_run(&self, pane_id: &str, command: &str) -> Result<(), String> {
        // `pane run` emits plain (often empty) stdout, never a JSON
        // envelope — routing it through `call()` made every env export
        // "fail" on a successful run (live: job hlp-1-r1, pane w4:p13).
        // Success is the exit status, exactly like the raw `pane read`
        // capture style (herding-receipt-source D1).
        let out = Command::new("herdr")
            .args(["pane", "run", pane_id, command])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("herdr pane run {pane_id}: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!("herdr pane run {pane_id} exited {}: {}", out.status, stderr.trim()));
        }
        Ok(())
    }

    fn agent_start(
        &self,
        job_id: &str,
        kind: &str,
        pane_id: &str,
        args: &[String],
    ) -> Result<(), String> {
        let mut argv: Vec<&str> =
            vec!["agent", "start", job_id, "--kind", kind, "--pane", pane_id, "--timeout", "60000"];
        if !args.is_empty() {
            argv.push("--");
            for a in args {
                argv.push(a);
            }
        }
        self.call(&argv).map(|_| ())
    }

    fn agent_status(&self, job_id: &str) -> Option<String> {
        let v = self.call(&["agent", "list"]).ok()?;
        let agents = v.get("result")?.get("agents")?.as_array()?;
        let entry = agents.iter().find(|a| {
            a.get("name").and_then(Value::as_str) == Some(job_id)
                || a.get("pane_id").and_then(Value::as_str) == Some(job_id)
        })?;
        entry.get("agent_status").and_then(Value::as_str).map(str::to_string)
    }

    fn pane_close(&self, pane_id: &str) -> Result<(), String> {
        self.call(&["pane", "close", pane_id]).map(|_| ())
    }

    fn pane_send_key(&self, pane_id: &str, key: &str) -> Result<(), String> {
        self.call(&pane_send_key_argv(pane_id, key)).map(|_| ())
    }

    fn agent_prompt(&self, job_id: &str, prompt: &str, until: &str, timeout_ms: u64) -> Result<(), String> {
        let timeout = timeout_ms.to_string();
        self.call(&["agent", "prompt", job_id, prompt, "--wait", "--until", until, "--timeout", &timeout])
            .map(|_| ())
    }

    fn agent_wait(&self, job_id: &str, timeout_ms: u64) -> Option<String> {
        let timeout = timeout_ms.to_string();
        let v = self
            .call(&["agent", "wait", job_id, "--until", "idle", "--until", "done", "--timeout", &timeout])
            .ok()?;
        extract_agent_wait_status(&v)
    }

    fn pane_alive(&self, pane_id: &str) -> bool {
        // Mirrors `wave::live_pane_ids_via_herdr`'s parse: a bare array or
        // `{"panes": […]}`, an explicit `error` envelope, or any other
        // shape all fail CLOSED (not alive) — this is a refusal gate, not
        // an occupancy estimate.
        let Ok(v) = self.call(&["pane", "list"]) else { return false };
        if v.get("error").is_some_and(|e| !e.is_null()) {
            return false;
        }
        let result = v.get("result").cloned().unwrap_or(Value::Null);
        let panes = match &result {
            Value::Array(a) => a.clone(),
            Value::Object(o) => match o.get("panes") {
                Some(Value::Array(a)) => a.clone(),
                _ => return false,
            },
            _ => return false,
        };
        panes.iter().any(|p| p.get("pane_id").and_then(Value::as_str) == Some(pane_id))
    }

    fn pane_read(&self, pane_id: &str) -> Result<String, String> {
        let out = Command::new("herdr")
            .args(["pane", "read", pane_id])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("herdr pane read {pane_id}: {e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!("herdr pane read {pane_id} exited {}: {}", out.status, stderr.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    fn process_info(&self, pane_id: &str) -> Liveness {
        // D2 fail-open: any error, non-zero exit, error envelope, or unparseable body returns Unknown.
        let Ok(v) = self.call(&["pane", "process-info", "--pane", pane_id]) else {
            return Liveness::Unknown;
        };
        parse_process_info(&v)
    }
}

fn parse_process_info(v: &Value) -> Liveness {
    if v.get("error").is_some_and(|e| !e.is_null()) {
        return Liveness::Unknown;
    }
    let Some(result) = v.get("result") else {
        return Liveness::Unknown;
    };
    let info = result.get("process_info").unwrap_or(result);
    let shell_pid = info.get("shell_pid").and_then(Value::as_u64).map(|p| p as u32);
    let Some(fg_array) = info.get("foreground_processes").and_then(Value::as_array) else {
        return Liveness::Unknown;
    };
    // AGENT-PRESENT: at least one foreground entry whose pid != shell_pid (never a name match)
    let active_pid = fg_array.iter().find_map(|p| {
        let pid = p.get("pid").and_then(Value::as_u64).map(|p| p as u32)?;
        if shell_pid != Some(pid) {
            Some(pid)
        } else {
            None
        }
    });
    if let Some(pid) = active_pid {
        Liveness::Alive { pid }
    } else {
        Liveness::Absent
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// pure decisions — split direction, poll timing, pane lifecycle
// ═══════════════════════════════════════════════════════════════════════════

/// herding-split-serialize D2's split rule: the direction follows WHICH
/// pane was chosen as the parent, not how many panes the tab holds.
/// Splitting the caller's OWN pane goes `right` — that one split creates
/// the worker column on the main pane's right. Splitting any other pane
/// goes `down` — the worker column grows, stacking each new worker under
/// the previous one, and the main pane is never touched again.
///
/// D2 supersedes herding-pane-slides D1, whose rule answered from the
/// tab's pane count alone. That rule kept the main pane in the candidate
/// set, so five spawns on a 173x50 tab cut the human's own pane from 50
/// rows to 13 while every worker kept 25. The human needs their pane
/// readable at all times; a worker only needs enough width to accept a
/// submission.
///
/// A `down` split still leaves width UNTOUCHED, so width narrows at most
/// once — for the first worker only (`MIN_PANE_WIDTH`'s evidence).
///
/// Pure: takes one already-made comparison, touches no process.
fn split_direction(parent_is_own_pane: bool) -> &'static str {
    if parent_is_own_pane {
        "right"
    } else {
        "down"
    }
}

/// Below this width a submitted prompt never lands, not merely renders
/// oddly: herdr's own `agent prompt --wait` returns `agent_prompt_stalled`
/// before the agent ever processes it. hps-13: this guards the pane the
/// WORKER actually gets — the resulting CHILD of a split, never the parent
/// being split (hps-12 originally checked the parent, the wrong side of a
/// narrowing split, where the child is only a fraction of the parent's
/// width — `first_split_geometry` computes which fraction).
/// Evidence, not taste — live 2026-08-21, tab root 120x43, three concurrent
/// `execute_new` spawns: the first split produced a 60-column child that
/// carried a full `agy` round to a written ack and result file, end to end;
/// the other two, splitting an already-halved 60-wide sibling, produced
/// 30-column children and BOTH died mid-submission with herdr's
/// `agent_prompt_stalled` ("agent prompt produced no observed state change
/// within 5000 ms; status is idle"). 60 is the last width this evidence
/// proves works; 30 is the first it proves stalls; the boundary between
/// them is UNMEASURED, so the minimum takes the known-good value rather
/// than a guess in that gap.
const MIN_PANE_WIDTH: u64 = 60;

/// hps-12/hps-13: `None` when `resulting_child_width` is workable,
/// `Some(message)` naming the parent pane, the width its split-off child
/// would land at, the minimum, and the remedy when it is not. Pure —
/// called BEFORE `pane_split`, so a refused split creates no pane and
/// starts no agent (the caller still has a fresh-tab fallback to try
/// first, hps-13 — this alone is never the final word).
fn narrow_pane_refusal(pane_id: &str, resulting_child_width: u64) -> Option<String> {
    if resulting_child_width >= MIN_PANE_WIDTH {
        return None;
    }
    Some(format!(
        "splitting pane {pane_id} would leave the new child pane {resulting_child_width} columns wide, below \
         the {MIN_PANE_WIDTH}-column minimum a worker needs to render its own prompts and accept submissions"
    ))
}

/// herding-split-serialize D2's first-split geometry, pure: for the ONE
/// `right` split that carves the worker column out of the caller's own
/// pane, the columns the child actually lands at, plus the `--ratio` herdr
/// needs to produce them.
///
/// Columns first, ratio second — the width is the thing D2 constrains and
/// the thing `narrow_pane_refusal` measures; the ratio is only the wire
/// encoding. The child takes one third of the parent, floored at
/// `MIN_PANE_WIDTH` (a worker below it cannot accept a submission at all)
/// and capped at half (the main pane stays strictly the larger share
/// whenever the parent is wide enough for both). Floor before cap: on a
/// parent too narrow for a 60-column child the cap wins, the child lands
/// under the minimum, and `narrow_pane_refusal` refuses it into the
/// `tab_create` fresh-tab path (hps-13) instead of handing a worker a
/// sliver.
///
/// herdr's `--ratio` is the share the PARENT KEEPS, not the share the
/// child gets — measured live 2026-08-21 against herdr 0.8.0 on a fresh
/// 173x50 tab: `pane split --direction right --ratio 0.25` left the parent
/// 43 columns and handed the child 130. So the ratio is
/// `(parent - child) / parent`; a re-split of that 130-column pane with
/// the ratio this function computes for a 60-column child
/// (`70/130 = 0.5384615…`) landed the child at exactly 60. `0.5` was
/// symmetric and could never tell the two readings apart, which is why
/// this had to be measured rather than assumed.
fn first_split_geometry(parent_width: u64) -> (u64, f64) {
    let child = (parent_width / 3).max(MIN_PANE_WIDTH).min(parent_width / 2);
    if parent_width == 0 {
        // Never observed (herdr always reports a real rect); an even split
        // is the harmless answer, and the 0-column child refuses anyway.
        return (child, DOWN_SPLIT_RATIO);
    }
    (child, (parent_width - child) as f64 / parent_width as f64)
}

/// A `down` split divides the parent's HEIGHT and leaves its width alone,
/// so D2 puts no constraint on it: workers stack evenly inside the column
/// they share, exactly as before.
const DOWN_SPLIT_RATIO: f64 = 0.5;

/// The resolved split parent: which pane to split, which direction
/// (herding-split-serialize D2), the `--ratio` that split takes, and
/// whether ITS RESULTING CHILD is too narrow to work (hps-13: the guard
/// moved to the child side of the split).
struct SplitParent {
    pane_id: String,
    direction: &'static str,
    ratio: f64,
    refusal: Option<String>,
}

/// herding-split-serialize D2: the caller's pane is the MAIN pane and stays
/// the largest. It is split EXACTLY ONCE — the first spawn takes a column on
/// its right — and never again. So the parent is the roomiest pane EXCLUDING
/// `own_pane`; only when the tab holds nothing but the caller's own pane is
/// that pane the parent, and that one split is what creates the worker
/// column. Every later spawn therefore lands on a worker pane and splits
/// `down` inside the column (`split_direction`).
///
/// D2 supersedes hps-12's "roomiest pane overall". That rule kept the main
/// pane in the candidate set, so it kept winning on area and kept being
/// split: five spawns on a 173x50 tab left the human's own pane 13 rows tall
/// while every worker held 25.
///
/// hps-13 still holds, now over D2's ratio: the width guard checks the
/// RESULTING CHILD's width, never the chosen parent's own. A `right` split
/// hands the child `first_split_geometry`'s columns; a `down` split leaves
/// width unchanged, so the parent's own width is already the child's.
///
/// Pure, over an already-parsed pane list: `panes` is `None` when the
/// layout could not be read at all, and the parent choice, the direction
/// and the width refusal all fail OPEN to `own_pane`/`right`/no-refusal in
/// that case — the same fail-open habit the geometry read always had. An
/// empty (or candidate-less) list falls back the same way, carrying the
/// old unconditional `0.5`, since a fallback with no readable rect has no
/// width to compute a share from. Ties over area break toward the LAST
/// entry (`Iterator::max_by_key`'s own rule) — an arbitrary but
/// deterministic choice, since herdr's own list order carries no other
/// meaning here.
///
/// psd-12: a `caller_is_worker` caller (a herding worker spawning its own
/// workers) is already IN the worker column, so the roomiest-other-pane rule
/// would pick the human's main pane. Its parent is its own pane, split
/// `down`: the new worker stacks under its caller, and the same width guard
/// (and so the fresh-tab fallback) applies. An unreadable layout or one that
/// does not name the caller fails open to that same own-pane `down` split.
fn resolve_split_parent(panes: Option<&[PaneGeom]>, own_pane: &str, caller_is_worker: bool) -> SplitParent {
    if caller_is_worker {
        let width = panes.and_then(|list| list.iter().find(|p| p.pane_id == own_pane)).map(|p| p.width);
        return SplitParent {
            pane_id: own_pane.to_string(),
            direction: "down",
            ratio: DOWN_SPLIT_RATIO,
            refusal: width.and_then(|w| narrow_pane_refusal(own_pane, w)),
        };
    }
    let chosen = panes.and_then(|list| {
        // D2: the caller's own pane is a candidate ONLY while it is alone
        // in the tab — that is the one split it ever takes.
        let mut candidates: Vec<&PaneGeom> = list.iter().filter(|p| p.pane_id != own_pane).collect();
        if candidates.is_empty() {
            candidates = list.iter().collect();
        }
        candidates.into_iter().max_by_key(|p| p.width.saturating_mul(p.height))
    });
    match chosen {
        Some(p) => {
            let direction = split_direction(p.pane_id == own_pane);
            let (resulting_child_width, ratio) = if direction == "right" {
                first_split_geometry(p.width)
            } else {
                (p.width, DOWN_SPLIT_RATIO)
            };
            SplitParent {
                pane_id: p.pane_id.clone(),
                direction,
                ratio,
                refusal: narrow_pane_refusal(&p.pane_id, resulting_child_width),
            }
        }
        None => SplitParent {
            pane_id: own_pane.to_string(),
            direction: "right",
            ratio: DOWN_SPLIT_RATIO,
            refusal: None,
        },
    }
}

/// The workspace half of a herdr pane id (`"w4:p31"` → `"w4"`, herdr's own
/// colon-separated shape) — hps-13's `tab_create` fallback hands herdr the
/// SAME workspace the caller's own pane already reports, never a guessed
/// one. Falls back to the whole id on the (never-observed) shape without a
/// colon, rather than panicking over a herdr id format change.
fn pane_workspace(pane_id: &str) -> &str {
    pane_id.split(':').next().unwrap_or(pane_id)
}

/// How long a queued spawn waits for the pane-split lock before it gives up
/// and splits unserialized. Generous ON PURPOSE: the ack wait a worker is
/// judged by is 180s, so a budget well under that lets several queued spawns
/// take their turn one after another and still ack in time, while a budget
/// at or above it would turn a slow queue into the very timeout this lock
/// exists to prevent.
const SPLIT_LOCK_WAIT: Duration = Duration::from_secs(120);

/// hss-2: the whole pane-split decision — read the tab's layout, choose the
/// parent and direction, then create the pane — under ONE cross-process
/// lock, returning the new worker pane's id.
///
/// The lock is the point. Every spawn is its own process, and the layout
/// read is what makes them disagree: five concurrent spawns from one tab
/// (live 2026-08-21) each read a layout still showing the caller's pane
/// ALONE, each answered "right" from `split_direction`, and all five
/// right-split — panes p3R p3S p3T p3V p3W, with worker 5 dying on the 180s
/// ack wait. Reading the layout under the lock and releasing only once the
/// pane EXISTS means the next spawn's read already counts this pane, so it
/// picks that worker pane as the parent (D2) and answers "down".
///
/// Fail OPEN, the same habit the layout read (`resolve_split_parent`'s
/// `None` arm) and the hps-8 workspace-trust pre-flight already follow: a
/// busy budget or a broken lock file warns and splits anyway. A spawn that
/// never happens is worse than a mis-directed one.
///
/// `lock_wait` is the acquire budget — `SPLIT_LOCK_WAIT` at the one
/// production call site. It is a parameter, not a read of the const, so the
/// budget-spent fail-open branch is provable in a test that takes
/// milliseconds instead of two minutes.
fn split_worker_pane(
    herdr: &dyn PaneTransport,
    own_pane: &str,
    cwd: &Path,
    job_id: &str,
    main_root: &Path,
    lock_wait: Duration,
    caller_is_worker: bool,
) -> Result<String, String> {
    // Held for the whole body: the guard releases in `Drop`, at the return
    // below, by which point the new pane already exists.
    let _split_lock = match split_lock::acquire(main_root, job_id, lock_wait) {
        Ok(held) => {
            if held.is_none() {
                eprintln!(
                    "bee herding run: the herding pane-split lock stayed busy for {}s — splitting anyway",
                    lock_wait.as_secs()
                );
            }
            held
        }
        Err(e) => {
            eprintln!("bee herding run: could not take the herding pane-split lock ({e}) — splitting anyway");
            None
        }
    };

    let layout = herdr.pane_layout(own_pane);
    let parent = resolve_split_parent(layout.as_deref(), own_pane, caller_is_worker);
    match parent.refusal {
        None => herdr.pane_split(&parent.pane_id, parent.direction, parent.ratio, cwd),
        // hps-13: no pane in the caller's tab clears the child-width guard
        // — a refusal here would still be a sliver's fault, not a fresh
        // tab's, so try a fresh tab FIRST and refuse only if that fails too.
        // The new tab's root pane is used directly, with no split call at
        // all, so the worker starts at full width.
        Some(width_msg) => {
            let workspace = pane_workspace(own_pane);
            herdr.tab_create(workspace, cwd, job_id).map_err(|create_err| {
                format!("{width_msg}; tried opening a fresh tab instead and that failed too: {create_err}")
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PollDecision {
    Continue,
    ResultReady,
    TimedOutIdle,
    TimedOutCeiling,
    PausedLimit,
    Died { pid: Option<u32> },
    /// D3: herdr reported `blocked` this tick — ends the wait at once,
    /// ahead of the idle timeout and the ceiling.
    Blocked,
    Marked(mailbox::Mark),
    ModelMismatch,
}

/// The whole D5 timing rule, pure: a result already present short-circuits
/// everything else; otherwise the absolute ceiling caps the wait REGARDLESS
/// of a fresh heartbeat (checked first, so it wins a tie with the idle
/// check); a died process observation (D1/D3) reports died before idle;
/// a heartbeat gone stale past `idle_timeout_secs` times out (or pauses on
/// a limit if the pane text matches LIMIT_PATTERNS); a fresh one lets the
/// wait continue.
fn decide_poll(
    now_ms: i64,
    started_at_ms: i64,
    last_heartbeat_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    result_ready: bool,
    pane_text: Option<&str>,
    liveness_died: Option<Option<u32>>,
    silent_idle: bool,
) -> PollDecision {
    if result_ready {
        return PollDecision::ResultReady;
    }
    if now_ms.saturating_sub(started_at_ms) >= (ceiling_secs as i64).saturating_mul(1000) {
        return PollDecision::TimedOutCeiling;
    }
    if let Some(pid) = liveness_died {
        return PollDecision::Died { pid };
    }
    if silent_idle {
        return PollDecision::TimedOutIdle;
    }
    if now_ms.saturating_sub(last_heartbeat_ms) >= (idle_timeout_secs as i64).saturating_mul(1000) {
        if let Some(text) = pane_text
            && find_limit_match(text).is_some() {
                return PollDecision::PausedLimit;
            }
        return PollDecision::TimedOutIdle;
    }
    PollDecision::Continue
}

fn should_close_pane(valid_result: bool, close_always: bool) -> bool {
    close_always || valid_result
}

struct PollTick {
    result_ready: bool,
    heartbeat_fresh: bool,
    pane_text: Option<String>,
    liveness: Option<Liveness>,
    blocked: bool,
    mark: Option<mailbox::Mark>,
    silent_idle: bool,
}

/// The loop `decide_poll` drives: sleep, observe, decide, repeat until a
/// non-`Continue` decision. `tick`/`sleep`/`now` are injected so a test
/// drives the whole loop — not just one call to `decide_poll` — with a
/// simulated clock and no real sleep (see `tests` below).
fn run_poll_loop(
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    poll_interval: Duration,
    mut tick: impl FnMut(bool) -> PollTick,
    mut sleep: impl FnMut(Duration),
    mut now: impl FnMut() -> i64,
) -> PollDecision {
    let mut last_heartbeat_ms = started_at_ms;
    let mut absent_reads = 0u32;
    let mut last_seen_pid: Option<u32> = None;
    loop {
        sleep(poll_interval);
        let tick_now_ms = now();
        let heartbeat_already_stale = tick_now_ms.saturating_sub(last_heartbeat_ms)
            >= (idle_timeout_secs as i64).saturating_mul(1000);
        let observed = tick(heartbeat_already_stale);
        if let Some(mark @ (mailbox::Mark::Interrupted | mailbox::Mark::Cancelled)) = observed.mark {
            return PollDecision::Marked(mark);
        }
        if observed.blocked && !observed.result_ready {
            return PollDecision::Blocked;
        }
        if observed.heartbeat_fresh {
            last_heartbeat_ms = tick_now_ms;
        }
        if let Some(liveness) = observed.liveness {
            match liveness {
                Liveness::Alive { pid } => {
                    last_seen_pid = Some(pid);
                    absent_reads = 0;
                }
                Liveness::Unknown => {
                    absent_reads = 0;
                }
                Liveness::Absent => {
                    absent_reads += 1;
                }
            }
        }
        let liveness_died = if absent_reads >= 3 {
            Some(last_seen_pid)
        } else {
            None
        };
        let decision = decide_poll(
            tick_now_ms,
            started_at_ms,
            last_heartbeat_ms,
            idle_timeout_secs,
            ceiling_secs,
            observed.result_ready,
            observed.pane_text.as_deref(),
            liveness_died,
            observed.silent_idle,
        );
        if decision != PollDecision::Continue {
            return decision;
        }
    }
}

/// D4: single-quotes `value` for a POSIX shell, escaping any embedded
/// single quote as `'\''` (close the quote, an escaped literal quote,
/// reopen) — the standard shell-injection-safe spelling.
fn shell_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// D4's one-line env export: `export K='v' K2='v2' …`, keys in `env`'s own
/// (sorted, `BTreeMap`) order, every value single-quoted. Callers only
/// invoke this when `env` is non-empty — an empty map is never sent.
fn build_export_line(env: &BTreeMap<String, String>) -> String {
    let assignments: Vec<String> = env.iter().map(|(k, v)| format!("{k}={}", shell_single_quote(v))).collect();
    format!("export {}", assignments.join(" "))
}

pub(crate) const PASSTHROUGH_ENV_VARS: [&str; 3] = [
    "BEE_DISPATCH_ID",
    "BEE_RELEASE_VERSION",
    "BEE_SESSION_ID",
];

fn export_depth(passthrough: &mut BTreeMap<String, String>, limits: super::wave::HerdingLimits, depth: u64) {
    if limits.depth.is_some() {
        passthrough.insert("BEE_HERDING_DEPTH".to_string(), (depth + 1).to_string());
    }
}

pub(crate) fn resolve_pane_env_passthrough_from<F>(lookup: F) -> BTreeMap<String, String>
where
    F: Fn(&str) -> Option<String>,
{
    let mut passthrough = BTreeMap::new();
    let dispatch_id = lookup("BEE_DISPATCH_ID");
    let has_dispatch_id = dispatch_id
        .as_deref()
        .map(str::trim)
        .map(|s| !s.is_empty())
        .unwrap_or(false);

    if !has_dispatch_id {
        return passthrough;
    }

    for &var in &PASSTHROUGH_ENV_VARS {
        if let Some(val) = lookup(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                passthrough.insert(var.to_string(), trimmed.to_string());
            }
        }
    }
    passthrough
}

/// herding-start-retry D1: a freshly split pane's shell may not have
/// reached its prompt when `agent start` fires — herdr refuses with
/// `agent_pane_busy` ("not an available shell"; live dogfood hee-1 and the
/// hsr-1 eval both hit it). Retry the start, bounded, ~1s apart; any error
/// that is not the busy shape fails immediately as before.
const START_RETRY_ATTEMPTS: u32 = 10;

fn is_pane_busy_error(e: &str) -> bool {
    e.contains("agent_pane_busy") || e.contains("not an available shell")
}

/// herding-prompt-stall D1: herdr's own five-second stall detector — a
/// prompt sent from a non-`working` state that produces no observed
/// lifecycle change within the `--timeout` window comes back
/// `agent_prompt_stalled` instead of herdr waiting indefinitely. Mirrors
/// `is_pane_busy_error`'s house style: a small predicate over herdr's error
/// string, so the caller can branch a stall away from an ordinary transport
/// error.
fn is_agent_prompt_stalled(e: &str) -> bool {
    e.contains("agent_prompt_stalled")
}

/// herding-prompt-stall D1/D4 (hps-11): herdr's OTHER `agent prompt --wait`
/// failure shape — the submission itself landed (herdr's own five-second
/// stall detector did not fire), only the state did not settle inside
/// bee's `--timeout` window. Distinct from `is_agent_prompt_stalled`: a
/// stall means no submission was observed at all, a timeout means one WAS
/// made. Mirrors `is_agent_prompt_stalled`'s house style — a small
/// substring predicate over herdr's error string — captured live from
/// `{"error":{"code":"timeout","message":"timed out waiting for agent
/// status"}}`.
fn is_agent_prompt_timeout(e: &str) -> bool {
    e.contains("\"code\":\"timeout\"") || e.contains("timed out waiting for agent status")
}

fn start_with_retry(
    start: &mut dyn FnMut() -> Result<(), String>,
    sleep: &mut dyn FnMut(Duration),
    clear_input: &mut dyn FnMut(),
) -> Result<(), String> {
    let mut last = String::new();
    for attempt in 1..=START_RETRY_ATTEMPTS {
        match start() {
            Ok(()) => return Ok(()),
            Err(e) if is_pane_busy_error(&e) => {
                last = e;
                if attempt < START_RETRY_ATTEMPTS {
                    clear_input();
                    sleep(POLL_INTERVAL * 5);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(format!("{last} (after {START_RETRY_ATTEMPTS} start attempts, shell never became available)"))
}

/// herdr's `agent_prompt --wait --until working --timeout` window
/// (herding-prompt-stall D1, raised by hps-11): setting this to EXACTLY
/// herdr's own five-second stall detector gave the wait no room at all —
/// bee's own client-side deadline and herdr's internal detector raced for
/// the same instant, so bee's deadline routinely won and bee saw a bare
/// `{"error":{"code":"timeout",...}}` before herdr's detector ever got to
/// fire (or the agent got to settle). Captured live on a healthy pane:
/// `--timeout 5000` returned `timeout`; `--timeout 20000` on the SAME pane
/// returned a `working` observation and the brief landed. Comfortably
/// above herdr's 5s window, not padding it further.
const AGENT_PROMPT_TIMEOUT_MS: u64 = 20_000;

/// herding-prompt-stall D4 (hps-6 narrows the cadence, decisions unchanged):
/// how many times the idempotent pointer is (re)sent while the agent keeps
/// returning to a ready state (`idle`/`done`) with neither the round's ack
/// file nor its result file present — bounded, mirroring
/// `START_RETRY_ATTEMPTS`'s house style, never an infinite resend loop. This
/// bound is NEVER consumed by a healthy `working` agent: polling a `working`
/// agent burns no resend attempts at all, only wall-clock time against
/// `ACK_WAIT_BUDGET_SECS` below.
const DELIVERY_RESEND_ATTEMPTS: u32 = 10;

/// hps-6: the wall-clock ceiling on the WHOLE delivery wait, from the first
/// send to the ack (or result) appearing — about how long a slow first agent
/// turn takes to read a brief and write its ack, never about how fast the
/// poll ticks. Deliberately well under `DEFAULT_IDLE_TIMEOUT_SECS` (900s): a
/// delivery that is still unacked this far in is a stuck submission, not a
/// slow worker, and should fail as `NeverAcked` long before the round's own
/// idle timeout would ever fire.
const ACK_WAIT_BUDGET_SECS: u64 = 180;

/// hps-6: which of `deliver_pointer`'s two independent bounds ran out —
/// named so `DeliveryError::NeverAcked`'s message tells the two apart
/// instead of leaving the reader to guess which one fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NeverAckedBound {
    /// The agent kept returning to `idle`/`done` with no ack, and the
    /// pointer was resent `DELIVERY_RESEND_ATTEMPTS` times.
    ResendAttempts,
    /// The wall-clock `ACK_WAIT_BUDGET_SECS` window elapsed — whether the
    /// agent was still `working`, flapping ready/working, or unreadable.
    AckWaitBudget,
}

/// herding-prompt-stall D1/D3: the delivery outcomes `deliver_pointer` can
/// return, kept distinct because each gets its own message and neither ever
/// triggers a resend loop.
#[derive(Debug)]
enum DeliveryError {
    /// D3: the pane already reported `blocked` (an approval or question UI)
    /// before the pointer was ever sent.
    Blocked,
    /// An ordinary herdr-call failure, unrelated to the agent's lifecycle
    /// (herdr missing, a non-zero exit, an unparseable body).
    Transport(String),
    /// hps-6: one of the two bounds above ran out and neither the round's
    /// ack file nor its result file ever appeared — herdr's own lifecycle
    /// state (a successful "working" observation) is never enough on its
    /// own any more.
    NeverAcked { bound: NeverAckedBound, attempts: u32 },
    /// D6 (hps-14): the resend bound ran out and EVERY send inside it came
    /// back `agent_prompt_stalled` — herdr never observed so much as a
    /// lifecycle change, let alone an ack. Kept distinct from `NeverAcked`:
    /// that variant means the agent took the text and never confirmed it;
    /// this one means the agent never took the text at all.
    NeverDelivered { attempts: u32 },
}

impl std::fmt::Display for DeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeliveryError::Blocked => write!(
                f,
                "pane is blocked (herdr recognized an approval or question UI) before the prompt was ever sent"
            ),
            DeliveryError::Transport(e) => write!(f, "{e}"),
            DeliveryError::NeverAcked { bound: NeverAckedBound::ResendAttempts, attempts } => write!(
                f,
                "resent the pointer {attempts} time(s) (the agent kept going ready with no ack) but neither the \
                 round's ack file nor its result file ever appeared"
            ),
            DeliveryError::NeverAcked { bound: NeverAckedBound::AckWaitBudget, attempts } => write!(
                f,
                "waited past the {ACK_WAIT_BUDGET_SECS}s ack-wait budget ({attempts} send(s) made) but neither the \
                 round's ack file nor its result file ever appeared"
            ),
            DeliveryError::NeverDelivered { attempts } => write!(
                f,
                "resent the pointer {attempts} time(s) and every submission stalled (herdr observed no lifecycle \
                 change at all) — the agent never took the text, unlike a never-acked submission it did take"
            ),
        }
    }
}

/// herding-prompt-stall D4 (narrows D1; supersedes herding-pointer-delivery
/// D1 / herding-receipt-state D1; hps-6 narrows the cadence below, decisions
/// unchanged): herdr's own atomic submit-and-observe — `herdr agent prompt
/// <job> <text> --wait --until working --timeout <ms>` — still sends the
/// pointer. `agent_prompt`'s reply now sorts into THREE outcomes, not two
/// (hps-11). A pane already `blocked` (checked before the send is even
/// attempted — there is no point submitting into a pane waiting on an
/// unrelated question) still fails FAST as a hard delivery error.
/// `agent_prompt_stalled` (no observed lifecycle change at all within
/// herdr's own five-second window) no longer does (D6, hps-14): a stall
/// proves the submission had not landed AT THAT INSTANT, not that it never
/// will, so it joins the SAME bounded retry the ready-with-no-ack path
/// below already uses instead of ending the run on the first occurrence —
/// live evidence: a fresh, full-width pane's `agent_prompt_stalled` reply,
/// with the IDENTICAL prompt typed by hand seconds later on that same pane
/// delivered at once (docs/history/herding-prompt-stall/CONTEXT.md). A
/// `timeout` reply is different: the submission WAS made, only the state did not
/// settle inside bee's own wait window — that is not a delivery failure,
/// so it falls straight through into the same ack poll a successful send
/// enters, exactly like the `Ok(())` branch below with no ack yet. A
/// successful "working" observation is no longer the receipt either way:
/// herdr lifecycle state
/// proved unreliable on its own (a boot flap through
/// unknown/working/idle/done satisfied the old transition test and
/// receipted a pointer a booting TUI discarded — live: job trust-par-2,
/// docs/history/herding-prompt-stall/CONTEXT.md). The receipt is now the
/// worker's OWN ack file, or the round's result file for an ultra-fast
/// round that finishes before an ack is ever observed (`result_present()`,
/// kept as the pre-existing escape, `ack_present()` added beside it).
///
/// hps-6's cadence, once a send has gone out: `working` is the HEALTHY
/// path, so it is polled, never resent — a worker reading a ten-kilobyte
/// brief must see exactly one send. The pointer is idempotent, so a resend
/// only fires once the agent has gone back to a READY state (`idle`/`done`,
/// D2's vocabulary) with STILL no ack — that is the actual signature of a
/// submission the TUI dropped, not a slow worker. `blocked` still ends the
/// wait at once, whether observed before the first send or mid-poll, never
/// swallowed by another attempt; a stall (D6, hps-14) does not — it is
/// retried under this SAME resend, sleeping the existing `POLL_INTERVAL`
/// backoff before resending the idempotent pointer, checked against the
/// ack and result files between attempts exactly as the ready-with-no-ack
/// path already is, so a worker mid-write on an earlier submission is never
/// resent into needlessly. The wait is bounded two ways —
/// `DELIVERY_RESEND_ATTEMPTS` resends and the wall-clock
/// `ACK_WAIT_BUDGET_SECS` — and exhausting the resend bound ends it as
/// `NeverAcked` when at least one send got past herdr's stall detector, or
/// as `NeverDelivered` when EVERY send in the bound stalled — distinct
/// wording so the reader can tell "the agent never took the text" from
/// "the agent took it and never acked".
fn deliver_pointer(
    pointer: &str,
    prompt: &mut dyn FnMut(&str) -> Result<(), String>,
    status: &mut dyn FnMut() -> Option<String>,
    activity_working: &mut dyn FnMut() -> bool,
    ack_present: &mut dyn FnMut() -> bool,
    result_present: &mut dyn FnMut() -> bool,
    sleep: &mut dyn FnMut(Duration),
    now: &mut dyn FnMut() -> i64,
) -> Result<(), DeliveryError> {
    let started_ms = now();
    let mut sends = 0u32;
    let mut stalls = 0u32;
    loop {
        if status().as_deref() == Some("blocked") {
            return Err(DeliveryError::Blocked);
        }
        sends += 1;
        if sends > DELIVERY_RESEND_ATTEMPTS {
            return Err(if stalls == DELIVERY_RESEND_ATTEMPTS {
                DeliveryError::NeverDelivered { attempts: DELIVERY_RESEND_ATTEMPTS }
            } else {
                DeliveryError::NeverAcked {
                    bound: NeverAckedBound::ResendAttempts,
                    attempts: DELIVERY_RESEND_ATTEMPTS,
                }
            });
        }
        match prompt(pointer) {
            Ok(()) => {
                if ack_present() || result_present() {
                    return Ok(());
                }
            }
            Err(_) if ack_present() || result_present() => return Ok(()),
            Err(e) if is_agent_prompt_stalled(&e) && !activity_working() => {
                // D6 (hps-14): a stall proves the submission had not landed
                // AT THAT INSTANT, not that it never will — sleep the same
                // backoff the ready-with-no-ack path already sleeps, then
                // let the outer loop resend under the SAME bounds, never
                // returning early here.
                stalls += 1;
                sleep(POLL_INTERVAL);
                continue;
            }
            Err(e) if is_agent_prompt_stalled(&e) => {
                // herding-activity-hook D3: the guard above did not fire
                // because the agent's OWN activity record says `working` —
                // so herdr's "no observed lifecycle change" is herdr's
                // blind spot, not the agent's. `working` satisfies the
                // submit-observed check, so this falls through into the
                // ack poll exactly as a `timeout` reply does instead of
                // resending into a worker already reading the brief. Only
                // reachable for a stalled reply: `activity_working` is
                // consulted nowhere else, and with no fresh activity record
                // it is always false, which leaves the arms below — and the
                // whole hookless path — byte-identical to before.
            }
            Err(e) if is_agent_prompt_timeout(&e) => {
                // The submission WAS made — herdr's own stall detector
                // never fired, only bee's wait window ran out before the
                // state settled. Not a delivery failure: fall through into
                // the same ack poll a successful send enters below.
            }
            Err(e) => return Err(DeliveryError::Transport(e)),
        }

        // Sent successfully, no ack or result yet: poll (never resend)
        // until the ack/result appears, the pane goes blocked, the agent
        // goes back to ready with still no ack (resend), or the wall-clock
        // budget runs out.
        loop {
            if now().saturating_sub(started_ms) >= (ACK_WAIT_BUDGET_SECS as i64).saturating_mul(1000) {
                return Err(DeliveryError::NeverAcked { bound: NeverAckedBound::AckWaitBudget, attempts: sends });
            }
            sleep(POLL_INTERVAL);
            if ack_present() || result_present() {
                return Ok(());
            }
            match status().as_deref() {
                Some("blocked") => return Err(DeliveryError::Blocked),
                Some("idle") | Some("done") => break, // ready again, still no ack — resend
                _ => {}                                // working/unknown — healthy, keep polling
            }
        }
    }
}

/// herding-prompt-stall D2 (narrows herding-run-ready-wait D1): polls
/// `status()` until the agent reports `idle` OR `done` — herdr states
/// `done` is the same underlying ready-for-input state for a tab that has
/// not been seen in the focused UI, CLI reads never mark a tab seen, and
/// every pane this verb splits carries `--no-focus`, so `done` is the
/// NORMAL resting state of a bee worker pane; idle-only rejected a pane
/// that was ready. D3: a `blocked` status ends the wait at once — the
/// ready-wait ceiling and its sleeps are never burned on a question nobody
/// is going to answer. Check-then-sleep: an agent already idle/done is
/// accepted with zero sleeps, and a 0-second ceiling with no status is
/// exhausted immediately — both drive the tests without a real clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadyOutcome {
    Ready,
    Blocked,
    TimedOut,
}

fn wait_for_agent_ready(
    ready_wait_secs: u64,
    poll_interval: Duration,
    mut status: impl FnMut() -> Option<String>,
    mut sleep: impl FnMut(Duration),
    mut now: impl FnMut() -> i64,
) -> ReadyOutcome {
    let started = now();
    loop {
        match status().as_deref() {
            Some("idle") | Some("done") => return ReadyOutcome::Ready,
            Some("blocked") => return ReadyOutcome::Blocked,
            _ => {}
        }
        if now().saturating_sub(started) >= (ready_wait_secs as i64).saturating_mul(1000) {
            return ReadyOutcome::TimedOut;
        }
        sleep(poll_interval);
    }
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// herding-activity-hook D3: read the job's activity record — the herded
/// agent's OWN reported state, written by the `activity` hook running
/// inside its pane — through the same plain `std::fs` seam every other
/// mailbox read in this file uses. Every failure is `None`: no file, an
/// unreadable file, a half-written one, a record fenced out by round or by
/// age. `None` is not an error anywhere — it means "this pane has no hook",
/// which is the ordinary case for a hookless agent kind and the exact state
/// this whole feature is an upgrade FROM.
fn read_activity(bee_dir: &Path, job_id: &str, round: u32, now_ms: i64) -> Option<mailbox::ActivityState> {
    let text = std::fs::read_to_string(mailbox::activity_path(bee_dir, job_id)).ok()?;
    mailbox::parse_activity_text(&text, round, now_ms)
}

/// D3: the ONE wrapper every wait point's status read goes through — the
/// agent's own hook answer FIRST, the screen classifier (herdr's
/// `agent_status` / `agent_wait`) as the fallback. Only the two states D3
/// names are answered here:
///
/// * `blocked` / `waiting_input` -> `"blocked"`, so the wait ends at once —
///   this is the live trust-dialog miss (herding-prompt-stall D5) the hook
///   sees exactly and the screen read did not;
/// * `working` -> `"working"`, which the callers already treat as the
///   healthy, poll-never-resend path.
///
/// `idle` and `exited` deliberately fall through to `fallback`: D3 makes
/// the hook an upgrade over the screen classifier for the two states it is
/// BETTER at, never a replacement that would let a hook's own idea of idle
/// stand in for herdr's ready-for-input observation. With no fresh record
/// this function is exactly `fallback()`, so a hookless agent kind keeps
/// today's behavior byte for byte.
///
/// D3 again, at the boundary: nothing here touches `ack-N.json` or
/// `result-N.json`. Delivered and done stay file-proven; this only decides
/// how a WAIT reads the pane.
fn status_with_activity(
    bee_dir: &Path,
    job_id: &str,
    round: u32,
    now_ms: i64,
    fallback: &mut dyn FnMut() -> Option<String>,
) -> Option<String> {
    match read_activity(bee_dir, job_id, round, now_ms) {
        Some(mailbox::ActivityState::Blocked) | Some(mailbox::ActivityState::WaitingInput) => {
            Some("blocked".to_string())
        }
        Some(mailbox::ActivityState::Working) => Some("working".to_string()),
        _ => fallback(),
    }
}

/// D3's submit-observed half, kept as its own probe rather than read off
/// `status_with_activity`: `deliver_pointer`'s stall branch must react ONLY
/// to the hook's own `working`, never to a `working` the screen classifier
/// guessed at — that separation is what keeps the hookless path unchanged.
fn activity_says_working(bee_dir: &Path, job_id: &str, round: u32, now_ms: i64) -> bool {
    matches!(read_activity(bee_dir, job_id, round, now_ms), Some(mailbox::ActivityState::Working))
}

/// Read `last_status` from `job.json` if present.
fn read_last_status(bee_dir: &Path, job_id: &str) -> Option<String> {
    let path = mailbox::job_path(bee_dir, job_id);
    match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(Value::Object(m)) => {
            m.get("last_status").and_then(Value::as_str).map(str::to_string)
        }
        _ => None,
    }
}

/// D2: Check if the activity record is older than `mailbox::ACTIVITY_FRESHNESS_SECS`.
/// Returns false if there is no activity file, invalid JSON, or round < current_round.
fn activity_is_stale(bee_dir: &Path, job_id: &str, current_round: u32, now_ms: i64) -> bool {
    let Ok(text) = std::fs::read_to_string(mailbox::activity_path(bee_dir, job_id)) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    let Some(obj) = value.as_object() else {
        return false;
    };
    let Some(round) = obj.get("round").and_then(Value::as_u64).and_then(|r| u32::try_from(r).ok()) else {
        return false;
    };
    if round < current_round {
        return false;
    }
    let Some(at_str) = obj.get("at").and_then(Value::as_str) else {
        return false;
    };
    let Ok(dt) = chrono::DateTime::parse_from_rfc3339(at_str) else {
        return false;
    };
    let at_ms = dt.timestamp_millis();
    now_ms.saturating_sub(at_ms) > mailbox::ACTIVITY_FRESHNESS_SECS.saturating_mul(1000)
}

/// Check if there is a fresh activity record for `current_round`.
fn is_fresh_activity(bee_dir: &Path, job_id: &str, current_round: u32, now_ms: i64) -> bool {
    read_activity(bee_dir, job_id, current_round, now_ms).is_some()
}

/// In the run poll tick: compute the D2 word.
/// `stalled` = the activity record is older than `mailbox::ACTIVITY_FRESHNESS_SECS` AND `process_info` is `Liveness::Alive`;
/// `recovered` = the first fresh read after a stalled one;
/// otherwise the word `status_with_activity` already yields.
///
/// Transitions `last_status` in `job.json` using `mailbox::transition_status`.
/// When it returns `Some((from, to))` with `to != "working"`, outputs:
/// `herding: job <id> <to>`.
fn tick_d2_status(
    bee_dir: &Path,
    job_id: &str,
    pane_id: &str,
    min_round: u32,
    tick_now: i64,
    tick_index: u64,
    herdr: &dyn PaneTransport,
    progress: &mut dyn FnMut(&str),
) -> (Option<String>, Option<Liveness>) {
    let is_stale = activity_is_stale(bee_dir, job_id, min_round, tick_now);
    let liveness = if is_stale || tick_index.is_multiple_of(10) {
        Some(herdr.process_info(pane_id))
    } else {
        None
    };
    let is_alive = matches!(liveness, Some(Liveness::Alive { .. }));

    let status = if is_stale && is_alive {
        Some("stalled".to_string())
    } else if is_fresh_activity(bee_dir, job_id, min_round, tick_now)
        && read_last_status(bee_dir, job_id).as_deref() == Some("stalled")
    {
        Some("recovered".to_string())
    } else {
        status_with_activity(bee_dir, job_id, min_round, tick_now, &mut || herdr.agent_status(job_id))
    };

    if let Some(ref word) = status
        && let Some((_from, to)) = mailbox::transition_status(bee_dir, job_id, word)
            && to != "working" {
                progress(&format!("herding: job {job_id} {to}"));
            }

    (status, liveness)
}


/// The last few lines of a pane's capture, for a blocked-pane error's
/// remedy text — enough to show WHAT is being asked without dumping a full
/// screen (reuses `PaneTransport::pane_read`).
fn pane_tail_from_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(8);
    lines[start..].join("\n")
}

fn pane_tail(herdr: &dyn PaneTransport, pane_id: &str) -> String {
    let text = herdr.pane_read(pane_id).unwrap_or_default();
    pane_tail_from_text(&text)
}

/// D3: the one message every blocked wait point returns — names the job,
/// the pane, shows its tail, and states the remedy. `blocked` is herdr's
/// whole mechanism for an approval or question UI: bee carries no
/// agent-specific trust-prompt pattern table.
fn blocked_message(job_id: &str, pane_id: &str, tail: &str) -> String {
    format!(
        "job {job_id} pane {pane_id} is blocked (herdr recognized an approval or question UI) — \
remedy: answer the prompt in pane {pane_id}, or pre-authorize whatever it is asking so the agent \
stops asking\npane tail:\n{tail}"
    )
}

/// hps-7 (D3, D5): upgrades a give-up wait's GENERIC message once
/// `find_prompt_diagnosis` names a matching line — same shape as
/// `blocked_message`: names the job and pane, quotes the matched line
/// verbatim, states the remedy, and (hps-9) appends the same `pane_tail`
/// `blocked_message` uses — a clipped narrow-pane capture's matched line can
/// be a short fragment (an arrow-key nav footer, e.g.) that alone does not
/// show what the prompt actually asked; the tail does. Diagnosis-only:
/// called only from a path that has already decided to stop waiting, never
/// as part of deciding whether to keep waiting.
fn diagnosis_message(job_id: &str, pane_id: &str, matched_line: &str, generic: &str, tail: &str) -> String {
    format!(
        "{generic} — pane {pane_id} (job {job_id}) shows what looks like an unanswered prompt: \
\"{matched_line}\" — remedy: answer the prompt in pane {pane_id}, or pre-authorize whatever it is \
asking so the agent stops asking\npane tail:\n{tail}"
    )
}

/// hps-7 (D5), hrc-3 (D3): the one call every give-up wait point makes on its way out,
/// through the existing `pane_read` seam. A match upgrades `generic` via
/// `diagnosis_message`, carrying the same `pane_tail` (hps-9) `blocked_message`
/// uses; no match appends `pane_tail`; a failing `pane_read` returns `generic` UNCHANGED,
/// byte for byte — a `pane_read` failure must never turn a real timeout into
/// a different error.
fn diagnose_giveup(herdr: &dyn PaneTransport, job_id: &str, pane_id: &str, generic: String) -> String {
    let Ok(text) = herdr.pane_read(pane_id) else { return generic };
    let tail = pane_tail_from_text(&text);
    match find_prompt_diagnosis(&text) {
        Some(line) => diagnosis_message(job_id, pane_id, &line, &generic, &tail),
        None => format!("{generic}\npane tail:\n{tail}"),
    }
}

/// Builds the remedy string emitted in JSON output on `RunOutcome::SpawnFailed` (hrc-3, D4).
/// Names how to inspect the forensics pane and unwind claims/reservations.
fn spawn_failed_remedy(cell_id: Option<&str>, agent: Option<&str>, pane_id: Option<&str>) -> String {
    let inspect = match pane_id {
        Some(p) => format!("inspect pane {p} (herdr pane read {p}); "),
        None => String::new(),
    };
    let unwind = match cell_id {
        Some(cell) => match agent {
            Some(a) => format!("unwind: bee cells unclaim --id {cell}; bee reservations release --agent {a} --cell {cell}"),
            None => format!("unwind: bee cells unclaim --id {cell}; bee reservations release --cell {cell}"),
        },
        None => "unwind: no --cell-id was given, release any claim you took by hand".to_string(),
    };
    format!("{inspect}{unwind}")
}

/// hps-8 (D5): the resolved outcome of one workspace-trust pre-flight
/// attempt. `execute_new` turns a `Warning` into one eprintln! line naming
/// the file and what was wrong, then proceeds regardless — tests read this
/// value directly instead of capturing stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TrustPreflightOutcome {
    /// `cwd` was already present in the trusted array — no rewrite.
    AlreadyTrusted,
    /// `cwd` was appended and the file rewritten.
    Appended,
    /// Fail-open: the file could not be read, its contents did not parse
    /// as JSON, the declared key was missing or not an array, or the
    /// rewritten file could not be written back.
    Warning(String),
}

/// hps-8 (D5): pre-seeds a foreign tool's own workspace-trust store so a
/// herd agent that gates on it (Antigravity's `agy`, e.g.) never meets its
/// trust dialog in a brand-new `bee worktree new` directory — `bee` carries
/// no knowledge of what the file means, only that `trust.key` names an
/// array of trusted absolute paths inside `trust.file` (already `~`-expanded
/// by `wave::parse_workspace_trust`). FAIL-OPEN throughout: every branch
/// that cannot proceed returns `Warning` instead of an error, and the
/// caller lets the run continue either way — a foreign tool's config being
/// unreadable or unwritable must never fail a bee run. Never rewrites
/// anything beyond appending `cwd` to the named array.
fn preflight_workspace_trust(trust: &WorkspaceTrust, cwd: &Path) -> TrustPreflightOutcome {
    let file = Path::new(&trust.file);
    let raw = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => return TrustPreflightOutcome::Warning(format!("could not read {} ({e})", trust.file)),
    };
    let mut value: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => return TrustPreflightOutcome::Warning(format!("{} is not valid JSON ({e})", trust.file)),
    };
    let Some(obj) = value.as_object_mut() else {
        return TrustPreflightOutcome::Warning(format!("{} is not a JSON object", trust.file));
    };
    let cwd_str = cwd.display().to_string();
    match obj.get_mut(trust.key.as_str()) {
        Some(Value::Array(paths)) => {
            if paths.iter().any(|p| p.as_str() == Some(cwd_str.as_str())) {
                return TrustPreflightOutcome::AlreadyTrusted;
            }
            paths.push(Value::String(cwd_str));
        }
        _ => {
            return TrustPreflightOutcome::Warning(format!(
                "{}: {:?} is missing or not an array",
                trust.file, trust.key
            ));
        }
    }
    match crate::fsutil::write_json_atomic(file, &value) {
        Ok(()) => TrustPreflightOutcome::Appended,
        Err(e) => TrustPreflightOutcome::Warning(format!("could not write {} ({e})", trust.file)),
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// the run itself
// ═══════════════════════════════════════════════════════════════════════════

/// The three typed refusals `--continue` can hit before it ever touches
/// `PaneTransport` for real (D3's "refuses typed when…" clause). Each names the
/// job id so the caller can tell which job it asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ContinueRefusal {
    /// No `.bee/mailbox/<job-id>/` directory, or no readable `job.json`
    /// inside it — there is no job to continue.
    JobDirMissing { job_id: String },
    /// The job dir exists but holds no `result-N.json` at all — a round
    /// this job never finished has nothing to continue FROM.
    NoPriorResult { job_id: String },
    /// `job.json` recorded no pane, or `herdr pane list` no longer shows
    /// the one it did record — the agent this job would prompt is gone.
    PaneGone { job_id: String, pane_id: Option<String> },
    /// The job has a mark of `cancelled` or `cancel_pending` (D4).
    Cancelled { job_id: String, mark: mailbox::Mark },
}

impl std::fmt::Display for ContinueRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContinueRefusal::JobDirMissing { job_id } => write!(
                f,
                "--continue {job_id}: no job mailbox found (no job.json under .bee/mailbox/{job_id}/) — \
                 run without --continue to start a new job"
            ),
            ContinueRefusal::NoPriorResult { job_id } => write!(
                f,
                "--continue {job_id}: no prior result-N.json in this job's mailbox — nothing to continue from"
            ),
            ContinueRefusal::PaneGone { job_id, pane_id: Some(p) } => write!(
                f,
                "--continue {job_id}: pane {p} is no longer alive (absent from `herdr pane list`) — cannot continue"
            ),
            ContinueRefusal::PaneGone { job_id, pane_id: None } => write!(
                f,
                "--continue {job_id}: job.json has no recorded pane — cannot continue"
            ),
            ContinueRefusal::Cancelled { job_id, mark } => match mark {
                mailbox::Mark::CancelPending => write!(
                    f,
                    "--continue {job_id}: job cancellation is pending — cannot continue. FIX: run `bee herding cancel {job_id}`"
                ),
                _ => write!(
                    f,
                    "--continue {job_id}: job was cancelled — cannot continue. FIX: run without --continue to start a new job"
                ),
            },
        }
    }
}

#[derive(Debug)]
enum RunOutcome {
    /// `--dry-run`: the rendered brief, for inspection — nothing spawned.
    DryRun(String),
    /// `--continue` refused before touching `PaneTransport` for real: the job dir,
    /// prior result, or recorded pane was missing (D3).
    ContinueRefused(ContinueRefusal),
    /// Could not even start: agent-command resolution, a pane operation, or
    /// `agent start` itself failed. Any pane this created is already closed
    /// by the time this variant is returned.
    SpawnFailed(String),
    /// A `result-N.json` was found and parsed — `status` may be `done` or
    /// `blocked`; either is a WELL-FORMED completion signal (D6's "valid
    /// result").
    Result(Box<MailboxResult>),
    /// A result file appeared but could not be read or did not pass the
    /// mailbox schema — never a valid result. `report_path` carries the
    /// round's report when one is on disk (pi-result-mailbox D1): a good
    /// report must never die with a broken result JSON, so the error and the
    /// path ride back together.
    Malformed { error: String, report_path: Option<String> },
    /// hps-7 (D5): carries the give-up message — `idle_timeout_message`'s
    /// generic text, or `diagnose_giveup`'s upgrade of it when the pane
    /// shows a matching line.
    TimedOutIdle(String),
    TimedOutCeiling,
    PausedLimit,
    Died { pid: Option<u32> },
    /// D3: herdr reported `blocked` during the round poll — the agent
    /// started and received its prompt, but the pane now shows an approval
    /// or question UI. Distinct from `SpawnFailed`: this fires mid-round,
    /// never before dispatch.
    PaneBlocked(String),
    /// D1: Escape sent to pane, pane kept open, job resumable via `--continue`.
    Interrupted,
    /// D4: Pane closed and process exit confirmed; job terminal.
    Cancelled,
    ModelMismatch(String),
}

pub(super) struct ExecResult {
    outcome: RunOutcome,
    pane_id: Option<String>,
    closed_pane: bool,
}

/// The round poll's idle-timeout give-up, GENERIC (hps-7): unchanged when
/// `diagnose_giveup` finds no match on the pane, upgraded when it does.
fn idle_timeout_message(idle_timeout_secs: u64) -> String {
    format!("no heartbeat for {idle_timeout_secs}s (idle timeout) — pane kept for inspection")
}

/// The round's own delivery moment: the LATER of `brief-N.txt` (bee wrote it
/// just before prompting) and `ack-N.json` (the worker wrote it the moment it
/// read the brief). `None` when neither file is there — a mailbox with no
/// delivery evidence at all cannot prove anything stale, so the probe below
/// accepts on `None` rather than dropping a report nobody can date.
fn round_delivered_at(bee_dir: &Path, job_id: &str, round: u32) -> Option<std::time::SystemTime> {
    [mailbox::brief_path(bee_dir, job_id, round), mailbox::ack_path(bee_dir, job_id, round)]
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok())
        .max()
}

/// The convention probe (pi-result-mailbox D1): `report-{round}.md` in the
/// job's own mailbox, accepted ONLY when it is at least as new as the round's
/// delivery moment. Returns `(path, note)` — exactly one of them at most:
///
/// * the file is missing → neither (a result with no report stays legal, and
///   nothing is said about a report nobody promised);
/// * the file is older than the round's own delivery → a NOTE, never a path.
///   That is the same-round resume case: the worker rewrote its result but
///   left the earlier attempt's report behind, and attaching it silently
///   would hand the orchestrator the wrong digest under the right name.
fn probe_report(bee_dir: &Path, job_id: &str, round: u32) -> (Option<String>, Option<String>) {
    let path = mailbox::report_path(bee_dir, job_id, round);
    let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
        return (None, None);
    };
    match round_delivered_at(bee_dir, job_id, round) {
        Some(delivered) if modified < delivered => (
            None,
            Some(format!(
                "{} is older than round {round}'s own brief — a stale report from an earlier attempt, not this result's",
                path.display()
            )),
        ),
        _ => (Some(path.display().to_string()), None),
    }
}

/// Resolve the report for a parsed result, at the ONE site that has
/// filesystem access (the envelope builder downstream stays pure). The
/// worker's DECLARED path wins — it named the file, and a declared path that
/// is not on disk becomes an explicit note rather than a silent fall back to
/// a guess. Nothing declared falls to `probe_report`.
fn resolve_report(bee_dir: &Path, job_id: &str, result: &mut MailboxResult) {
    if let Some(declared) = result.report_path.clone() {
        let raw = Path::new(&declared);
        let resolved =
            if raw.is_absolute() { raw.to_path_buf() } else { mailbox::mailbox_dir(bee_dir, job_id).join(raw) };
        if resolved.exists() {
            result.report_path = Some(resolved.display().to_string());
        } else {
            result.report_path = None;
            result.report_note =
                Some(format!("the result declared report_path \"{declared}\" but no file is there"));
        }
        return;
    }
    let (path, note) = probe_report(bee_dir, job_id, result.round);
    result.report_path = path;
    result.report_note = note;
}

fn read_result_for_round(bee_dir: &Path, job_id: &str, round: u32) -> RunOutcome {
    let path = mailbox::result_path(bee_dir, job_id, round);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            return RunOutcome::Malformed {
                error: format!("could not read {}: {e}", path.display()),
                report_path: probe_report(bee_dir, job_id, round).0,
            }
        }
    };
    match mailbox::parse_result_text(round, &text) {
        Ok(mut r) => {
            resolve_report(bee_dir, job_id, &mut r);
            mailbox::record_worker_status(bee_dir, job_id, &r);
            RunOutcome::Result(Box::new(r))
        }
        // D1: the report is found even here — a broken result JSON is exactly
        // when the worker's own write-up is worth the most.
        Err(e) => RunOutcome::Malformed {
            error: e.to_string(),
            report_path: probe_report(bee_dir, job_id, round).0,
        },
    }
}

fn read_result(bee_dir: &Path, job_id: &str) -> RunOutcome {
    let dir = mailbox::mailbox_dir(bee_dir, job_id);
    let entries: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect(),
        Err(e) => {
            return RunOutcome::Malformed {
                error: format!("could not list {}: {e}", dir.display()),
                report_path: None,
            }
        }
    };
    let round = match mailbox::select_latest_round(&entries) {
        Ok(r) => r,
        Err(e) => return RunOutcome::Malformed { error: e.to_string(), report_path: None },
    };
    read_result_for_round(bee_dir, job_id, round)
}

/// Appends the D9 dispatch.jsonl row and a wave-ledger row (the same
/// occupancy-facing ledger `bee herding record-worker` writes into) —
/// called exactly once, right after a real `agent start` succeeds. Both
/// appends are fail-open: a logging failure is reported to stderr, never
/// allowed to hide (or undo) the dispatch it is recording.
fn record_dispatch(main_root: &Path, opts: &Options, kind: &str, pane_id: &str) -> String {
    let ts = chrono::Utc::now().to_rfc3339();
    let mut m = Map::new();
    m.insert("ts".into(), Value::String(ts.clone()));
    m.insert("source".into(), Value::String("herding-run".into()));
    m.insert("job_id".into(), Value::String(opts.job_id.clone()));
    m.insert("kind".into(), Value::String(kind.to_string()));
    m.insert("pane_id".into(), Value::String(pane_id.to_string()));
    m.insert("cwd".into(), Value::String(opts.cwd.display().to_string()));
    m.insert("task".into(), Value::String(opts.task.clone()));
    if let Err(e) =
        crate::fsutil::append_jsonl(&main_root.join(".bee").join("logs").join("dispatch.jsonl"), &Value::Object(m))
    {
        eprintln!("bee herding run: could not append the dispatch log: {e}");
    }

    let worker = WorkerRow {
        name: opts.job_id.clone(),
        pane_id: pane_id.to_string(),
        worktree: opts.cwd.display().to_string(),
        task: opts.task.clone(),
        outcome: None,
        evidence: None,
        retryable: None,
    };
    let row = WaveRow {
        wave_id: opts.job_id.clone(),
        started_at: ts.clone(),
        workers: vec![worker],
    };
    if let Err(e) = wave_ledger::append_wave(main_root, &row) {
        eprintln!("bee herding run: could not append the wave ledger row: {e}");
    }
    ts
}

fn resolve_evidence(bee_dir: &Path, job_id: &str, outcome: &RunOutcome) -> Option<String> {
    let report = match outcome {
        RunOutcome::Result(r) => r.report_path.clone(),
        RunOutcome::Malformed { report_path, .. } => report_path.clone(),
        _ => None,
    };
    if let Some(p) = report {
        return Some(p);
    }
    let log = mailbox::log_path(bee_dir, job_id);
    if log.exists() {
        return Some(log.display().to_string());
    }
    None
}

fn record_outcome(main_root: &Path, opts: &Options, pane_id: &str, started_at: &str, result: &ExecResult) {
    let bee_dir = main_root.join(".bee");
    let evidence = resolve_evidence(&bee_dir, &opts.job_id, &result.outcome);
    let worker = WorkerRow {
        name: opts.job_id.clone(),
        pane_id: pane_id.to_string(),
        worktree: opts.cwd.display().to_string(),
        task: opts.task.clone(),
        outcome: Some(outcome_label(&result.outcome).to_string()),
        evidence,
        retryable: None,
    };
    let row = WaveRow {
        wave_id: opts.job_id.clone(),
        started_at: started_at.to_string(),
        workers: vec![worker],
    };
    if let Err(e) = wave_ledger::append_wave(main_root, &row) {
        eprintln!("bee herding run: could not append the wave ledger row: {e}");
    }
}

/// The whole verb, generic over `PaneTransport` so tests drive it with a fake
/// (production's only caller, `run()` below, passes `&RealHerdr`). Branches
/// on `--continue` (D3) right at the top: a fresh spawn and a follow-up
/// round share the poll loop (`wait_for_round`) and pane lifecycle, but
/// nothing else — a fresh spawn never reuses a pane, and `--continue` never
/// splits one.
/// `.bee/result-inbox/<token>/` — one directory per orchestrator session, the
/// pending markers its own drain reads. A token that cannot BE a directory
/// name (empty, blank, or carrying a path separator or `..`) resolves to
/// nothing: the marker is skipped and said out loud, never written somewhere
/// a token walked it to.
fn inbox_dir(bee_dir: &Path, token: &str) -> Option<PathBuf> {
    let token = token.trim();
    if token.is_empty() || token == "." || token == ".." || token.contains('/') || token.contains('\\') {
        return None;
    }
    Some(bee_dir.join("result-inbox").join(token))
}

/// pi-result-mailbox D6: write this job's PENDING marker for the session
/// named by `--inbox-session`, BEFORE the worker is spawned — the drain must
/// never be able to find a finished mailbox with no marker pointing at it.
/// The marker holds where to look (the job's mailbox) and what the result
/// belongs to (job id, cell id); the envelope itself is never copied here, so
/// there is exactly one copy of the truth.
///
/// Advisory: every failure is a stderr note and nothing more. A run that
/// cannot record its marker still does the work — losing the async delivery
/// is bad, refusing to dispatch over it is worse.
fn write_inbox_marker(bee_dir: &Path, opts: &Options) {
    let Some(token) = opts.inbox_session.as_deref() else { return };
    let Some(dir) = inbox_dir(bee_dir, token) else {
        eprintln!(
            "bee herding run: --inbox-session \"{token}\" is not a usable session token — no result-inbox marker written; this job's result is readable only from this command's own output"
        );
        return;
    };
    let mut m = Map::new();
    m.insert("job_id".into(), Value::String(opts.job_id.clone()));
    if let Some(seat) = &opts.seat {
        m.insert("seat".into(), Value::String(seat.clone()));
    }
    m.insert(
        "mailbox".into(),
        Value::String(mailbox::mailbox_dir(bee_dir, &opts.job_id).display().to_string()),
    );
    if let Some(cell) = &opts.cell_id {
        m.insert("cell_id".into(), Value::String(cell.clone()));
    }
    m.insert("created_at".into(), Value::String(chrono::Utc::now().to_rfc3339()));
    let marker = dir.join(format!("{}.json", opts.job_id));
    if let Err(e) = crate::fsutil::write_json_atomic(&marker, &Value::Object(m)) {
        eprintln!("bee herding run: could not write the result-inbox marker {}: {e}", marker.display());
    }
}

fn execute(opts: &Options, herdr: &dyn PaneTransport) -> ExecResult {
    if opts.no_pane {
        return execute_no_pane(opts);
    }
    // D6, structurally: the marker is written here — before `execute_new`
    // splits a pane, and before `execute_continue` prompts one — so no
    // finished result can exist before the marker that claims it. `--dry-run`
    // spawns nothing and therefore promises nothing: it leaves no marker for
    // a job that will never run.
    if !opts.dry_run {
        write_inbox_marker(&opts.main_root.join(".bee"), opts);
    }
    if opts.is_continue {
        execute_continue(opts, herdr)
    } else {
        execute_new(opts, herdr)
    }
}

fn stamp_paused_limit(bee_dir: &Path, job_id: &str, herdr: &dyn PaneTransport, pane_id: &str) {
    let raw_text = herdr.pane_read(pane_id).unwrap_or_default();
    let limit_reset_hint = find_limit_match(&raw_text).unwrap_or_default();
    let job_file_path = mailbox::job_path(bee_dir, job_id);
    let mut job_value: Value = match std::fs::read_to_string(&job_file_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
    {
        Some(v) => v,
        None => {
            eprintln!("bee herding run: could not read {} to stamp paused_limit", job_file_path.display());
            return;
        }
    };
    if let Value::Object(ref mut m) = job_value {
        m.insert("paused_limit_at".into(), Value::String(chrono::Utc::now().to_rfc3339()));
        m.insert("limit_reset_hint".into(), Value::String(limit_reset_hint));
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        eprintln!("bee herding run: could not stamp paused_limit into {}: {e}", job_file_path.display());
    }
}

/// The `wait_for_round` a fresh spawn and `--continue` share: sleep, poll
/// the mailbox for a `result-N.json` with `round >= min_round`, and check
/// heartbeat freshness (`log.txt` mtime, `herdr agent list` status) — the
/// SAME timing rule (`decide_poll`) either path runs under. A fresh spawn
/// passes `min_round: 1` (any round satisfies it, since none exist yet); a
/// `--continue` round passes the NEXT round explicitly, so an
/// already-present prior round's result file can never be mistaken for
/// this round's completion (D3's own "not the already-present round N").
fn wait_for_round(
    bee_dir: &Path,
    job_id: &str,
    pane_id: &str,
    min_round: u32,
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    herdr: &dyn PaneTransport,
) -> PollDecision {
    wait_for_round_driven(
        bee_dir,
        job_id,
        pane_id,
        min_round,
        started_at_ms,
        idle_timeout_secs,
        ceiling_secs,
        herdr,
        POLL_INTERVAL,
        std::thread::sleep,
        &mut |line| println!("{line}"),
    )
}

fn wait_for_round_driven(
    bee_dir: &Path,
    job_id: &str,
    pane_id: &str,
    min_round: u32,
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    herdr: &dyn PaneTransport,
    poll_interval: Duration,
    sleep: impl FnMut(Duration),
    progress: &mut dyn FnMut(&str),
) -> PollDecision {
    let log_file_path = mailbox::log_path(bee_dir, job_id);
    let ack_file_path = mailbox::ack_path(bee_dir, job_id, min_round);
    let mailbox_path = mailbox::mailbox_dir(bee_dir, job_id);
    let mut last_log_mtime: Option<std::time::SystemTime> = None;
    let mut last_ack_mtime: Option<std::time::SystemTime> = None;
    let mut tick_index: u64 = 0;
    run_poll_loop(
        started_at_ms,
        idle_timeout_secs,
        ceiling_secs,
        poll_interval,
        |heartbeat_already_stale| {
            tick_index += 1;
            let result_ready = std::fs::read_dir(&mailbox_path)
                .ok()
                .map(|rd| {
                    rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                        .collect::<Vec<_>>()
                })
                .and_then(|names| mailbox::latest_result_round(&names))
                .is_some_and(|round| round >= min_round);
            let mut heartbeat_fresh = false;
            if let Ok(meta) = std::fs::metadata(&log_file_path)
                && let Ok(modified) = meta.modified()
                    && last_log_mtime.is_none_or(|prev| modified > prev) {
                        last_log_mtime = Some(modified);
                        heartbeat_fresh = true;
                    }
            // herding-prompt-stall D4: the worker's ack file counts as a
            // heartbeat too, the SAME "mtime advanced since last observed"
            // rule as log.txt above — a worker that acked and is now
            // thinking for a long time is never read as dead off the ack
            // alone appearing once.
            if let Ok(meta) = std::fs::metadata(&ack_file_path)
                && let Ok(modified) = meta.modified()
                    && last_ack_mtime.is_none_or(|prev| modified > prev) {
                        last_ack_mtime = Some(modified);
                        heartbeat_fresh = true;
                    }
            // One status read serves both the heartbeat check and the
            // blocked check (herding-prompt-stall D3) — never two herdr
            // calls for one tick. herding-activity-hook D3 puts the agent's
            // own activity record ahead of that read, so a pane that went
            // blocked behind a screen the classifier reads as idle ends the
            // wait here instead of burning the whole idle timeout.
            // D2 projects stalled and recovered in the tick.
            let (status, liveness) = tick_d2_status(
                bee_dir,
                job_id,
                pane_id,
                min_round,
                now_ms(),
                tick_index,
                herdr,
                progress,
            );
            if status.as_deref() == Some("working") || status.as_deref() == Some("recovered") {
                heartbeat_fresh = true;
            }
            let blocked = status.as_deref() == Some("blocked");
            let mark = mailbox::read_mark(bee_dir, job_id).map(|(m, _)| m);
            let pane_text = if heartbeat_already_stale {
                herdr.pane_read(pane_id).ok()
            } else {
                None
            };
            PollTick { result_ready, heartbeat_fresh, pane_text, liveness, blocked, mark, silent_idle: false }
        },
        sleep,
        now_ms,
    )
}

fn resolve_job_feature(main_root: &Path, flag: Option<&str>, cell_id: Option<&str>) -> Option<String> {
    let clean = |f: &str| Some(f.trim().to_string()).filter(|f| !f.is_empty());
    flag.and_then(clean)
        .or_else(|| {
            let path = main_root.join(".bee").join("cells").join(format!("{}.json", cell_id?));
            let crate::fsutil::ReadJson::Parsed(cell) = crate::fsutil::read_json(&path) else { return None };
            cell.get("feature").and_then(Value::as_str).and_then(clean)
        })
        .or_else(|| {
            crate::verbs::state_group::session_binding(None, main_root).ok().and_then(|(_, lane)| lane)
        })
}

fn stamp_feature(job: &mut Value, feature: Option<&str>) {
    if let (Some(feature), Value::Object(m)) = (feature, job) {
        m.insert("feature".into(), Value::String(feature.to_string()));
    }
}

fn resolve_leader_session() -> Option<String> {
    resolve_leader_session_from(|k| std::env::var(k).ok())
}

fn resolve_leader_session_from<F>(get_env: F) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    let get_clean = |key: &str| {
        get_env(key)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    get_clean("BEE_SESSION_ID")
        .or_else(|| get_clean("CLAUDE_CODE_SESSION_ID"))
        .or_else(|| get_clean("PI_SESSION_ID"))
}

fn is_broker_running(main_root: &Path) -> bool {
    let now = chrono::Utc::now().timestamp();
    is_broker_running_at(main_root, now)
}

fn is_broker_running_at(main_root: &Path, now_epoch_secs: i64) -> bool {
    let heartbeat_path = main_root.join(".bee").join("supervisor").join("broker-heartbeat.json");
    let content = match std::fs::read_to_string(&heartbeat_path) {
        Ok(c) => c,
        Err(_) => return false,
    };
    let val: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let ts_val = match val.get("ts") {
        Some(v) => v,
        None => return false,
    };
    let ts_epoch_secs = if let Some(s) = ts_val.as_str() {
        if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
            dt.timestamp()
        } else if let Ok(n) = s.parse::<i64>() {
            if n > 1_000_000_000_000 {
                n / 1000
            } else {
                n
            }
        } else {
            return false;
        }
    } else if let Some(n) = ts_val.as_i64() {
        if n > 1_000_000_000_000 {
            n / 1000
        } else {
            n
        }
    } else if let Some(f) = ts_val.as_f64() {
        if f > 1_000_000_000_000.0 {
            (f / 1000.0) as i64
        } else {
            f as i64
        }
    } else {
        return false;
    };
    let age = now_epoch_secs - ts_epoch_secs;
    (-5..=90).contains(&age)
}

/// A fresh spawn: split a pane off the caller's own, `agent start` into it,
/// then wait for round 1.
fn execute_new(opts: &Options, herdr: &dyn PaneTransport) -> ExecResult {
    let bee_dir = opts.main_root.join(".bee");
    let files: Vec<String> = Vec::new();
    let spec = BriefSpec {
        job_id: &opts.job_id,
        task: &opts.task,
        worktree_root: &opts.cwd,
        files: &files,
        bee_dir: &bee_dir,
        round: 1,
        expertise: &opts.expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&spec);

    let mut job_value = serde_json::json!({
        "job_id": opts.job_id,
        "task": opts.task,
        "cwd": opts.cwd.display().to_string(),
        "round": 1,
        "idle_timeout_secs": opts.idle_timeout_secs,
        "ceiling_secs": opts.ceiling_secs,
        "close_always": opts.close_always,
        "created_at": chrono::Utc::now().to_rfc3339(),
        "base_sha": crate::verbs::detector::head_sha(&opts.cwd),
        "expertise": opts.expertise,
        "agent": opts.agent,
        "seat": opts.seat,
        "cell_id": opts.cell_id,
        "role": opts.role,
        "no_pane": opts.no_pane,
        "inbox_session": opts.inbox_session,
        "leader_session": resolve_leader_session(),
        "question_of": opts.question_of,
        "question_round": opts.question_round,
        "read_only": opts.read_only,
    });
    stamp_feature(&mut job_value, opts.feature.as_deref());
    let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", job_file_path.display())),
            pane_id: None,
            closed_pane: false,
        };
    }

    if opts.dry_run {
        return ExecResult { outcome: RunOutcome::DryRun(brief), pane_id: None, closed_pane: false };
    }

    let cfg = read_main_config(&opts.main_root);
    let (kind, args, env, workspace_trust) = match resolve_agent_command(&cfg, opts.agent.as_deref()) {
        Ok(quad) => quad,
        Err(e) => {
            return ExecResult { outcome: RunOutcome::SpawnFailed(e.to_string()), pane_id: None, closed_pane: false }
        }
    };

    // hps-8 (D5): pre-flight BEFORE the pane split and `agent_start`, never
    // after — a herd agent that gates on a per-workspace trust prompt
    // (Antigravity's `agy`, e.g.) must find its own workspace already
    // trusted the moment it boots into the freshly split pane. Fail-open:
    // a `Warning` is reported and the run proceeds regardless.
    if let Some(trust) = &workspace_trust
        && let TrustPreflightOutcome::Warning(msg) = preflight_workspace_trust(trust, &opts.cwd) {
            eprintln!("bee herding run: workspace-trust pre-flight failed ({msg}) — proceeding anyway");
        }

    let own_pane = match &opts.dispatch_pane {
        Some(p) => p.clone(),
        None => match herdr.pane_current() {
            Ok(p) => p,
            Err(e) => return ExecResult { outcome: RunOutcome::SpawnFailed(e), pane_id: None, closed_pane: false },
        },
    };
    // hss-2: the layout read and the split itself run under one
    // cross-process lock, so concurrent spawns from one tab see each other's
    // panes instead of all reading `pane_count` 1 and all splitting `right`.
    let new_pane = match split_worker_pane(
        herdr,
        &own_pane,
        &opts.cwd,
        &opts.job_id,
        &opts.main_root,
        SPLIT_LOCK_WAIT,
        opts.caller_is_worker,
    ) {
        Ok(p) => p,
        Err(e) => return ExecResult { outcome: RunOutcome::SpawnFailed(e), pane_id: None, closed_pane: false },
    };

    // D4 + herding-worker-standalone D2: the registry entry's env is
    // exported into the freshly split pane BEFORE the agent starts — so the
    // agent's own process inherits it — merged with the
    // `BEE_HERDING_WORKER=1` marker, which wins over any same-name
    // per-agent value. The marker means this export is sent on EVERY fresh
    // spawn, not only when the per-agent env is non-empty. Treated exactly
    // like a start failure: the agent never started, so the pane this call
    // just split is closed.
    // herding-activity-hook D2: the job id rides the SAME export, so the
    // `activity` hook running inside the pane knows which mailbox to write
    // its record into — a hook has no other way to learn it. Only the job
    // id: the ROUND changes under a `--continue` while this export fires
    // once, at the fresh spawn, so an exported round would go stale and lie.
    // The hook reads the round from the job's own mailbox instead.
    let mut pane_env = thin_peer_env(&cfg, is_claude_command(&kind), &env);
    // deploy-pane-authorization: a deploy dispatch's permit id, release
    // version and issuer session reach the pane that runs release.sh. The
    // map is empty unless the caller had BEE_DISPATCH_ID set, so an ordinary
    // worker keeps its own identity; the markers below still win.
    pane_env.extend(opts.pane_env_passthrough.clone());
    pane_env.insert("BEE_HERDING_WORKER".to_string(), "1".to_string());
    pane_env.insert("BEE_HERDING_JOB_ID".to_string(), opts.job_id.clone());
    let export_line = build_export_line(&pane_env);
    if let Err(e) = herdr.pane_run(&new_pane, &export_line) {
        let closed = herdr.pane_close(&new_pane).is_ok();
        if !closed {
            eprintln!("bee herding run: could not close pane {new_pane} after a failed env export");
        }
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("env export failed: {e}")),
            pane_id: Some(new_pane),
            closed_pane: closed,
        };
    }

    let mut args = args;
    if is_claude_command(&kind) && crate::hooks::thin_peer_switch_on(&cfg) {
        args.extend(cs::THIN_CLAUDE_FLAGS.iter().map(|s| s.to_string()));
    }
    let start_result = start_with_retry(
        &mut || herdr.agent_start(&opts.job_id, &kind, &new_pane, &args),
        &mut |d| std::thread::sleep(d),
        &mut || {
            let _ = herdr.pane_send_key(&new_pane, "ctrl+u");
        },
    );
    if let Err(e) = start_result {
        // role-dispatch.md §8's own cleanup rule: a start failure closes the
        // pane THIS call just split, before reporting.
        let closed = herdr.pane_close(&new_pane).is_ok();
        if !closed {
            eprintln!("bee herding run: could not close pane {new_pane} after a failed start");
        }
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("agent start failed: {e}")),
            pane_id: Some(new_pane),
            closed_pane: closed,
        };
    }

    // herding-run-ready-wait D1: the started agent must REPORT ready before
    // the brief is sent — `agent start`'s success can precede real input
    // readiness, and a brief typed into the boot banner is lost.
    let ready = wait_for_agent_ready(
        opts.ready_wait_secs,
        POLL_INTERVAL,
        || {
            status_with_activity(&bee_dir, &opts.job_id, 1, now_ms(), &mut || {
                herdr.agent_wait(&opts.job_id, POLL_INTERVAL.as_millis() as u64)
            })
        },
        std::thread::sleep,
        now_ms,
    );
    match ready {
        ReadyOutcome::Ready => {}
        ReadyOutcome::Blocked => {
            let tail = pane_tail(herdr, &new_pane);
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(blocked_message(&opts.job_id, &new_pane, &tail)),
                pane_id: Some(new_pane),
                closed_pane: false,
            };
        }
        ReadyOutcome::TimedOut => {
            let generic = format!(
                "agent never reported ready within {}s (ready-wait) — pane kept for inspection",
                opts.ready_wait_secs
            );
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(diagnose_giveup(herdr, &opts.job_id, &new_pane, generic)),
                pane_id: Some(new_pane),
                closed_pane: false,
            };
        }
    }

    // The brief body lives in brief-1.txt and the agent receives a ONE-LINE
    // pointer (herding-brief-file D1): a multi-line prompt is silently
    // dropped by at least one agent kind even when idle and ready. The
    // agent IS running past this point, so a failure here keeps the pane
    // as forensics (the standing failure rule), unlike the start failure
    // above.
    let brief_file = mailbox::brief_path(&bee_dir, &opts.job_id, 1);
    if let Err(e) = crate::fsutil::write_text_atomic(&brief_file, &brief) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", brief_file.display())),
            pane_id: Some(new_pane),
            closed_pane: false,
        };
    }
    let digest_file = mailbox::digest_path(&bee_dir, &opts.job_id, 1);
    let digest = mailbox::dispatch_digest(&opts.task, &files);
    if let Err(e) = crate::fsutil::write_text_atomic(&digest_file, &digest) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", digest_file.display())),
            pane_id: Some(new_pane),
            closed_pane: false,
        };
    }
    let pointer = mailbox::pointer_prompt(&brief_file);
    let round1_result = mailbox::result_path(&bee_dir, &opts.job_id, 1);
    let round1_ack = mailbox::ack_path(&bee_dir, &opts.job_id, 1);
    if let Err(e) = deliver_pointer(
        &pointer,
        &mut |p| herdr.agent_prompt(&opts.job_id, p, "working", AGENT_PROMPT_TIMEOUT_MS),
        &mut || status_with_activity(&bee_dir, &opts.job_id, 1, now_ms(), &mut || herdr.agent_status(&opts.job_id)),
        &mut || activity_says_working(&bee_dir, &opts.job_id, 1, now_ms()),
        &mut || round1_ack.exists(),
        &mut || round1_result.exists(),
        &mut |d| std::thread::sleep(d),
        &mut || now_ms(),
    ) {
        let msg = match &e {
            DeliveryError::Blocked => blocked_message(&opts.job_id, &new_pane, &pane_tail(herdr, &new_pane)),
            DeliveryError::NeverAcked { .. } | DeliveryError::NeverDelivered { .. } => {
                diagnose_giveup(herdr, &opts.job_id, &new_pane, format!("brief prompt failed after start: {e}"))
            }
            _ => format!("brief prompt failed after start: {e}"),
        };
        return ExecResult { outcome: RunOutcome::SpawnFailed(msg), pane_id: Some(new_pane), closed_pane: false };
    }

    let started_at = record_dispatch(&opts.main_root, opts, &kind, &new_pane);

    // Persist pane+agent identity into job.json (D3): the ONLY way a later
    // `--continue` can find this agent's pane again. Best-effort — a
    // failure here is reported, never allowed to hide the agent that IS
    // now running.
    if let Value::Object(ref mut m) = job_value {
        m.insert("pane_id".into(), Value::String(new_pane.clone()));
        m.insert("kind".into(), Value::String(kind.clone()));
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        eprintln!("bee herding run: could not record pane/kind into {}: {e}", job_file_path.display());
    }

    let started_at_ms = now_ms();
    let decision =
        wait_for_round(&bee_dir, &opts.job_id, &new_pane, 1, started_at_ms, opts.idle_timeout_secs, opts.ceiling_secs, herdr);
    write_job_usage(&bee_dir, &opts.job_id, pane_usage(&bee_dir, &opts.job_id, &kind));

    let outcome = match decision {
        PollDecision::ResultReady => read_result(&bee_dir, &opts.job_id),
        PollDecision::TimedOutIdle => {
            let generic = idle_timeout_message(opts.idle_timeout_secs);
            RunOutcome::TimedOutIdle(diagnose_giveup(herdr, &opts.job_id, &new_pane, generic))
        }
        PollDecision::TimedOutCeiling => RunOutcome::TimedOutCeiling,
        PollDecision::PausedLimit => {
            stamp_paused_limit(&bee_dir, &opts.job_id, herdr, &new_pane);
            RunOutcome::PausedLimit
        }
        PollDecision::Died { pid } => RunOutcome::Died { pid },
        PollDecision::Blocked => {
            let tail = pane_tail(herdr, &new_pane);
            RunOutcome::PaneBlocked(blocked_message(&opts.job_id, &new_pane, &tail))
        }
        PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
        PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
        PollDecision::Marked(mailbox::Mark::CancelPending) => unreachable!("cancel_pending never ends wait_for_round"),
        PollDecision::ModelMismatch => unreachable!("only the paseo loop refuses a model mismatch"),
        PollDecision::Continue => unreachable!("run_poll_loop only returns on a non-Continue decision"),
    };

    let valid_result = matches!(outcome, RunOutcome::Result(_));
    let close = !matches!(outcome, RunOutcome::PausedLimit | RunOutcome::Interrupted | RunOutcome::Cancelled)
        && should_close_pane(valid_result, opts.close_always);
    let closed_pane = if matches!(outcome, RunOutcome::Cancelled) {
        true
    } else if close {
        match herdr.pane_close(&new_pane) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("bee herding run: could not close pane {new_pane}: {e}");
                false
            }
        }
    } else {
        false
    };

    let res = ExecResult { outcome, pane_id: Some(new_pane.clone()), closed_pane };
    record_outcome(&opts.main_root, opts, &new_pane, &started_at, &res);
    res
}

/// Builds the child process environment, explicitly stripping leader session
/// identity and injecting the herding worker markers (D11).
pub(crate) fn resolve_paseo_workspace(
    cli: &dyn PaseoCli,
    main_root: &Path,
    cwd: &Path,
) -> Result<Option<String>, String> {
    use crate::verbs::worktree::paseo_ws;
    if !paseo::inside_paseo() {
        return Ok(paseo_ws::active_recorded_for_dir(cli, main_root, cwd));
    }
    paseo_ws::ensure_and_record(cli, main_root, cwd).map(Some).map_err(|err| {
        let dir = cwd.display();
        let fix = if paseo_ws::is_busy(&err) {
            "run the command again".to_string()
        } else {
            format!("paseo workspace create --path {dir} --isolation local, then re-run")
        };
        format!("paseo workspace for {dir} could not be found or created: {err} — FIX: {fix}")
    })
}

pub(crate) const THIN_PEER_CLAUDE_ENV: [(&str, &str); 5] = [
    ("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1"),
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
    ("ENABLE_CLAUDEAI_MCP_SERVERS", "false"),
    ("CLAUDE_CODE_DISABLE_BUNDLED_SKILLS", "1"),
    ("SLASH_COMMAND_TOOL_CHAR_BUDGET", "1"),
];

fn is_claude_command(kind: &str) -> bool {
    Path::new(kind).file_name().and_then(|f| f.to_str()) == Some("claude")
}

pub(crate) fn thin_peer_env(
    cfg: &Value,
    is_claude: bool,
    agent_env: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    if !(crate::hooks::thin_peer_switch_on(cfg) && is_claude) {
        return agent_env.clone();
    }
    let mut env: BTreeMap<String, String> =
        THIN_PEER_CLAUDE_ENV.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    env.extend(agent_env.clone());
    env
}

pub(crate) fn paseo_env_pairs(child_env: BTreeMap<String, String>) -> Vec<(String, String)> {
    child_env
        .into_iter()
        .filter(|(k, _)| !paseo::AGENT_SCOPE_VARS.contains(&k.as_str()))
        .collect()
}

pub(crate) fn build_child_env(
    ambient: impl IntoIterator<Item = (String, String)>,
    agent_env: &BTreeMap<String, String>,
    passthrough: &BTreeMap<String, String>,
    job_id: &str,
) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = ambient
        .into_iter()
        .filter(|(k, _)| !crate::session_identity::SESSION_ENV_VARS.contains(&k.as_str()))
        .collect();

    for (k, v) in agent_env {
        env.insert(k.clone(), v.clone());
    }
    for (k, v) in passthrough {
        env.insert(k.clone(), v.clone());
    }

    // Strip leader session IDs even if present in passthrough or agent_env
    for &var in &crate::session_identity::SESSION_ENV_VARS {
        env.remove(var);
    }

    let permitted = passthrough
        .get("BEE_DISPATCH_ID")
        .is_some_and(|v| !v.trim().is_empty());
    if permitted
        && let Some(session) = passthrough.get("BEE_SESSION_ID") {
            let trimmed = session.trim();
            if !trimmed.is_empty() {
                env.insert("BEE_SESSION_ID".to_string(), trimmed.to_string());
            }
        }

    env.insert("BEE_HERDING_WORKER".to_string(), "1".to_string());
    env.insert("BEE_HERDING_JOB_ID".to_string(), job_id.to_string());

    env
}

/// Builds child argv for a pi process following the native subagent pattern:
/// `--mode json -p --no-session`, followed by `--model`, `--thinking`, `--tools`
/// when present in the agent's configuration, and finally the task text.
pub(crate) fn build_child_argv(agent_args: &[String], task: &str) -> Vec<String> {
    let mut argv = vec![
        "--mode".to_string(),
        "json".to_string(),
        "-p".to_string(),
        "--no-session".to_string(),
    ];

    let find_opt = |name: &str| -> Option<String> {
        let mut it = agent_args.iter();
        while let Some(arg) = it.next() {
            if arg == name {
                return it.next().cloned();
            }
        }
        None
    };

    if let Some(m) = find_opt("--model") {
        argv.push("--model".to_string());
        argv.push(m);
    }
    if let Some(t) = find_opt("--thinking") {
        argv.push("--thinking".to_string());
        argv.push(t);
    }
    if let Some(tools) = find_opt("--tools") {
        argv.push("--tools".to_string());
        argv.push(tools);
    }

    argv.push(task.to_string());
    argv
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ChildOutput {
    pub(crate) assistant_text: String,
    pub(crate) usage: Option<Value>,
}

/// Parses stdout lines from a child process as JSONL, skipping noise lines
/// (e.g. mise banners), and extracting the assistant text and token usage.
pub(crate) fn parse_child_jsonl(stdout: &str) -> ChildOutput {
    let mut message_end_text = String::new();
    let mut deltas_text = String::new();
    let mut turn_end_text = String::new();
    let mut usage: Option<Value> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(obj) = val.as_object() else {
            continue;
        };

        let event_type = obj.get("type").and_then(Value::as_str).unwrap_or_default();

        match event_type {
            "message_end" => {
                if let Some(msg) = obj.get("message") {
                    if let Some(u) = msg.get("usage") {
                        usage = Some(u.clone());
                    }
                    if let Some(content) = msg.get("content").and_then(Value::as_array) {
                        let mut texts = Vec::new();
                        for item in content {
                            if item.get("type").and_then(Value::as_str) == Some("text")
                                && let Some(t) = item.get("text").and_then(Value::as_str) {
                                    texts.push(t);
                                }
                        }
                        if !texts.is_empty() {
                            message_end_text = texts.join("");
                        }
                    }
                } else if let Some(u) = obj.get("usage") {
                    usage = Some(u.clone());
                }
            }
            "message_update" => {
                if let Some(evt) = obj.get("assistantMessageEvent")
                    && evt.get("type").and_then(Value::as_str) == Some("text_delta")
                        && let Some(delta) = evt.get("delta").and_then(Value::as_str) {
                            deltas_text.push_str(delta);
                        }
            }
            "turn_end" => {
                if let Some(msg) = obj.get("message")
                    && let Some(content) = msg.get("content").and_then(Value::as_array) {
                        let mut texts = Vec::new();
                        for item in content {
                            if item.get("type").and_then(Value::as_str) == Some("text")
                                && let Some(t) = item.get("text").and_then(Value::as_str) {
                                    texts.push(t);
                                }
                        }
                        if !texts.is_empty() {
                            turn_end_text = texts.join("");
                        }
                    }
            }
            _ => {}
        }
    }

    let assistant_text = if !message_end_text.is_empty() {
        message_end_text
    } else if !deltas_text.is_empty() {
        deltas_text
    } else if !turn_end_text.is_empty() {
        turn_end_text
    } else {
        String::new()
    };

    ChildOutput {
        assistant_text,
        usage,
    }
}

fn pi_usage(u: &Value) -> Map<String, Value> {
    let num = |v: Option<&Value>| v.filter(|v| v.is_number()).cloned().unwrap_or(Value::Null);
    let mut m = Map::new();
    m.insert("input".into(), num(u.get("input")));
    m.insert("output".into(), num(u.get("output")));
    m.insert("cache_read".into(), num(u.get("cacheRead")));
    m.insert("cache_write".into(), num(u.get("cacheWrite")));
    m.insert("total_tokens".into(), num(u.get("totalTokens")));
    m.insert("cost_usd".into(), num(u.get("cost").and_then(|c| c.get("total"))));
    m.insert("cost_basis".into(), Value::Null);
    m
}

fn inspect_usage(u: &Value) -> Map<String, Value> {
    let num = |k: &str| u.get(k).filter(|v| v.is_number()).cloned().unwrap_or(Value::Null);
    let (input, output) = (num("inputTokens"), num("outputTokens"));
    let total = match (input.as_u64(), output.as_u64()) {
        (Some(i), Some(o)) => Value::from(i + o),
        _ => Value::Null,
    };
    let mut m = Map::new();
    m.insert("input".into(), input);
    m.insert("output".into(), output);
    m.insert("cache_read".into(), num("cachedInputTokens"));
    m.insert("cache_write".into(), Value::Null);
    m.insert("total_tokens".into(), total);
    m.insert("cost_usd".into(), num("totalCostUsd"));
    m.insert("cost_basis".into(), Value::Null);
    m
}

fn stamp_provider_cost_basis(m: &mut Map<String, Value>) {
    let tokens = m.get("total_tokens").and_then(Value::as_f64).unwrap_or(0.0);
    let basis = match m.get("cost_usd").and_then(Value::as_f64) {
        Some(cost) if cost == 0.0 && tokens > 0.0 => Value::from("zero-priced"),
        Some(_) => Value::from("provider"),
        None => Value::Null,
    };
    m.insert("cost_basis".into(), basis);
}

fn claude_transcript_usage(path: &Path) -> Result<Map<String, Value>, String> {
    if !path.is_file() {
        return Err(format!("claude transcript {} is not readable", path.display()));
    }
    let agg = crate::hooks::session_close::aggregate_usage(&crate::hooks::session_close::read_jsonl(path));
    if agg.models.0.is_empty() {
        return Err(format!("claude transcript {} has no usage entries", path.display()));
    }
    let sum = |f: fn(&crate::hooks::session_close::ModelAcc) -> f64| -> u64 {
        agg.models.0.iter().map(|(_, acc)| f(acc)).sum::<f64>() as u64
    };
    let (input, output, cache_read, cache_write) = (
        sum(|a| a.input),
        sum(|a| a.output),
        sum(|a| a.cache_read),
        sum(|a| a.cache_write),
    );
    let mut m = Map::new();
    m.insert("input".into(), Value::from(input));
    m.insert("output".into(), Value::from(output));
    m.insert("cache_read".into(), Value::from(cache_read));
    m.insert("cache_write".into(), Value::from(cache_write));
    m.insert("total_tokens".into(), Value::from(input + output + cache_read + cache_write));
    m.insert("cost_usd".into(), Value::Null);
    m.insert("cost_basis".into(), Value::from("subscription"));
    m.insert("source".into(), Value::from("claude-transcript"));
    Ok(m)
}

fn claude_session_usage(session_id: &str, projects_root: &Path) -> Result<Map<String, Value>, String> {
    let path = crate::verbs::report_usage::find_session_transcript(projects_root, session_id).ok_or_else(|| {
        format!("no claude transcript {session_id}.jsonl under {}", projects_root.display())
    })?;
    claude_transcript_usage(&path)
}

fn pane_usage(bee_dir: &Path, job_id: &str, kind: &str) -> Result<Map<String, Value>, String> {
    if !is_claude_command(kind) {
        return Err(format!("pane agent {kind} has no usage source"));
    }
    let activity = match crate::fsutil::read_json(&mailbox::activity_path(bee_dir, job_id)) {
        crate::fsutil::ReadJson::Parsed(v) => v,
        _ => return Err("claude pane worker left no activity.json, so its transcript is not known".to_string()),
    };
    let path = activity
        .get("transcript_path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .ok_or_else(|| "claude pane worker's activity.json has no transcript_path".to_string())?;
    claude_transcript_usage(Path::new(path))
}

fn add_usage(acc: &mut Map<String, Value>, add: Map<String, Value>) {
    for (k, v) in add {
        let sum = match (acc.get(&k), &v) {
            (_, Value::Null) => continue,
            (Some(a), b) if a.is_u64() && b.is_u64() => Value::from(a.as_u64().unwrap_or(0) + b.as_u64().unwrap_or(0)),
            (Some(a), b) if a.is_number() => Value::from(a.as_f64().unwrap_or(0.0) + b.as_f64().unwrap_or(0.0)),
            _ => v,
        };
        acc.insert(k, sum);
    }
}

fn pi_session_usage(text: &str) -> Option<Map<String, Value>> {
    let mut total: Option<Map<String, Value>> = None;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let usage = v
            .get("usage")
            .or_else(|| v.get("message").and_then(|m| m.get("usage")))
            .filter(|u| u.is_object());
        if let Some(u) = usage {
            let acc = total.get_or_insert_with(|| pi_usage(&Value::Null));
            add_usage(acc, pi_usage(u));
        }
    }
    total
}

fn round_usage(
    agent_id: &str,
    cli: &dyn PaseoCli,
    provider: Option<&str>,
    home: Option<&Path>,
    projects_root: &Path,
) -> Result<Map<String, Value>, String> {
    let inspect = cli.call(&paseo::inspect_argv(agent_id)).ok().and_then(|out| paseo::parse_inspect_full(&out));
    let mapped = inspect.and_then(|i| i.last_usage).map(|lu| inspect_usage(&lu));
    if let Some(mut m) = mapped.filter(|m| m.values().any(|v| !v.is_null())) {
        stamp_provider_cost_basis(&mut m);
        m.insert("source".into(), Value::from("inspect"));
        return Ok(m);
    }
    let record = home.and_then(|h| super::paseo_state::find_agent(h, agent_id));
    let provider = provider.or(record.as_ref().and_then(|r| r.provider.as_deref()));
    if provider == Some("claude") {
        let handle = record.and_then(|r| r.native_handle).ok_or_else(|| {
            "paseo inspect LastUsage has no usage numbers and the claude session is not known (no paseo agent state with persistence.nativeHandle)".to_string()
        })?;
        let direct = Path::new(&handle);
        return if direct.is_file() { claude_transcript_usage(direct) } else { claude_session_usage(&handle, projects_root) };
    }
    if provider != Some("pi") {
        return Err(format!(
            "paseo inspect LastUsage has no usage numbers and provider {} has no session usage source",
            provider.unwrap_or("unknown")
        ));
    }
    let handle = record
        .and_then(|r| r.native_handle)
        .ok_or_else(|| "paseo inspect LastUsage has no usage numbers and the pi session file is not known (no paseo agent state with persistence.nativeHandle)".to_string())?;
    let text = std::fs::read_to_string(&handle).map_err(|e| format!("pi session file {handle} is not readable: {e}"))?;
    let mut m = pi_session_usage(&text).ok_or_else(|| format!("pi session file {handle} has no usage entries"))?;
    stamp_provider_cost_basis(&mut m);
    m.insert("source".into(), Value::from("pi-session"));
    Ok(m)
}

fn record_round_usage(
    bee_dir: &Path,
    job_id: &str,
    agent_id: &str,
    cli: &dyn PaseoCli,
    provider: Option<&str>,
    home: Option<&Path>,
    projects_root: &Path,
) {
    write_job_usage(bee_dir, job_id, round_usage(agent_id, cli, provider, home, projects_root));
}

fn write_job_usage(bee_dir: &Path, job_id: &str, usage: Result<Map<String, Value>, String>) {
    let job_path = mailbox::job_path(bee_dir, job_id);
    if let crate::fsutil::ReadJson::Parsed(Value::Object(mut map)) = crate::fsutil::read_json(&job_path) {
        match usage {
            Ok(u) => {
                map.insert("usage".into(), Value::Object(u));
                map.remove("usage_unavailable");
            }
            Err(reason) => {
                map.insert("usage".into(), Value::Null);
                map.insert("usage_unavailable".into(), Value::String(reason));
            }
        }
        let _ = crate::fsutil::write_json_atomic(&job_path, &Value::Object(map));
    }
}

/// Executes a worker as a direct child process without creating a tmux pane (pnsd-2, D11).
pub(super) fn execute_no_pane(opts: &Options) -> ExecResult {
    let bee_dir = opts.main_root.join(".bee");
    if !opts.dry_run {
        write_inbox_marker(&bee_dir, opts);
    }
    let files: Vec<String> = Vec::new();
    let spec = BriefSpec {
        job_id: &opts.job_id,
        task: &opts.task,
        worktree_root: &opts.cwd,
        files: &files,
        bee_dir: &bee_dir,
        round: 1,
        expertise: &opts.expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&spec);

    let mut job_value = serde_json::json!({
        "job_id": opts.job_id,
        "task": opts.task,
        "cwd": opts.cwd.display().to_string(),
        "round": 1,
        "idle_timeout_secs": opts.idle_timeout_secs,
        "ceiling_secs": opts.ceiling_secs,
        "close_always": opts.close_always,
        "created_at": chrono::Utc::now().to_rfc3339(),
        "base_sha": crate::verbs::detector::head_sha(&opts.cwd),
        "expertise": opts.expertise,
        "agent": opts.agent,
        "seat": opts.seat,
        "cell_id": opts.cell_id,
        "role": opts.role,
        "no_pane": opts.no_pane,
        "inbox_session": opts.inbox_session,
        "leader_session": resolve_leader_session(),
        "question_of": opts.question_of,
        "question_round": opts.question_round,
        "read_only": opts.read_only,
    });
    stamp_feature(&mut job_value, opts.feature.as_deref());
    let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", job_file_path.display())),
            pane_id: None,
            closed_pane: false,
        };
    }

    if opts.dry_run {
        return ExecResult { outcome: RunOutcome::DryRun(brief), pane_id: None, closed_pane: false };
    }

    let cfg = read_main_config(&opts.main_root);
    let (kind, args, env, workspace_trust) = match resolve_agent_command(&cfg, opts.agent.as_deref()) {
        Ok(quad) => quad,
        Err(e) => {
            return ExecResult { outcome: RunOutcome::SpawnFailed(e.to_string()), pane_id: None, closed_pane: false };
        }
    };

    if let Some(trust) = &workspace_trust
        && let TrustPreflightOutcome::Warning(msg) = preflight_workspace_trust(trust, &opts.cwd) {
            eprintln!("bee herding run: workspace-trust pre-flight failed ({msg}) — proceeding anyway");
        }

    let child_env = build_child_env(
        std::env::vars(),
        &env,
        &opts.pane_env_passthrough,
        &opts.job_id,
    );

    let is_pi = kind == "pi" || Path::new(&kind).file_name().and_then(|f| f.to_str()) == Some("pi");
    let child_args = if is_pi {
        build_child_argv(&args, &opts.task)
    } else if args.iter().any(|a| a == "-c") {
        args.clone()
    } else {
        let mut a = args.clone();
        a.push(opts.task.clone());
        a
    };

    let mut cmd = Command::new(&kind);
    cmd.args(&child_args);
    cmd.envs(&child_env);
    cmd.current_dir(&opts.cwd);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(format!("could not spawn {kind}: {e}")),
                pane_id: None,
                closed_pane: false,
            };
        }
    };

    use std::io::Read;
    let mut stdout_handle = child.stdout.take().expect("stdout piped");
    let stdout_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_handle.read_to_end(&mut buf);
        buf
    });

    let mut stderr_handle = child.stderr.take().expect("stderr piped");
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_handle.read_to_end(&mut buf);
        buf
    });

    let start = std::time::Instant::now();
    let ceiling = Duration::from_secs(opts.ceiling_secs);
    let status_res = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Ok(st),
            Ok(None) => {
                if start.elapsed() >= ceiling {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err("ceiling");
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("wait_error");
            }
        }
    };

    let stdout_bytes = stdout_thread.join().unwrap_or_default();
    let stderr_bytes = stderr_thread.join().unwrap_or_default();

    let status = match status_res {
        Ok(s) => s,
        Err("ceiling") => {
            return ExecResult {
                outcome: RunOutcome::TimedOutCeiling,
                pane_id: None,
                closed_pane: false,
            };
        }
        Err(e) => {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(format!("wait failed: {e}")),
                pane_id: None,
                closed_pane: false,
            };
        }
    };

    if !status.success() {
        let stderr_str = String::from_utf8_lossy(&stderr_bytes);
        let stdout_str = String::from_utf8_lossy(&stdout_bytes);
        let err_msg = if !stderr_str.trim().is_empty() {
            stderr_str.trim().to_string()
        } else {
            format!("child process exited with status {status}: {}", stdout_str.trim())
        };
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(err_msg),
            pane_id: None,
            closed_pane: false,
        };
    }

    let stdout_str = String::from_utf8_lossy(&stdout_bytes);
    let output = parse_child_jsonl(&stdout_str);

    let report_path = mailbox::report_path(&bee_dir, &opts.job_id, 1);
    if !report_path.exists()
        && let Err(e) = crate::fsutil::write_text_atomic(&report_path, &output.assistant_text) {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(format!("could not write report {}: {e}", report_path.display())),
                pane_id: None,
                closed_pane: false,
            };
        }

    let res_file_path = mailbox::result_path(&bee_dir, &opts.job_id, 1);
    if res_file_path.exists() {
        let outcome = read_result_for_round(&bee_dir, &opts.job_id, 1);
        return ExecResult {
            outcome,
            pane_id: None,
            closed_pane: false,
        };
    }

    let summary = output
        .assistant_text
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or(&output.assistant_text)
        .trim()
        .to_string();

    let proof = if let Some(u) = output.usage.as_ref().map(pi_usage) {
        let tokens = u.get("total_tokens").and_then(Value::as_u64).unwrap_or(0);
        let cost_str = u
            .get("cost_usd")
            .and_then(Value::as_f64)
            .map(|c| format!(", cost: ${c:.6}"))
            .unwrap_or_default();
        format!("child process exited 0 (tokens: {tokens}{cost_str})")
    } else {
        "child process exited 0".to_string()
    };

    let res = MailboxResult {
        round: 1,
        status: MailboxStatus::Done,
        summary: summary.clone(),
        files_changed: Vec::new(),
        proof: proof.clone(),
        knowledge_used: None,
        principles_used: None,
        sync_ack: None,
        knowledge_wrong: None,
        options: Vec::new(),
        leaning: None,
        dissent: None,
        handback: Default::default(),
        report_path: Some(report_path.display().to_string()),
        report_note: None,
        question: None,
    };

    let res_value = serde_json::json!({
        "status": "done",
        "summary": summary,
        "files_changed": res.files_changed,
        "proof": proof,
        "report_path": res.report_path,
    });
    if let Err(e) = crate::fsutil::write_json_atomic(&res_file_path, &res_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write result {}: {e}", res_file_path.display())),
            pane_id: None,
            closed_pane: false,
        };
    }

    ExecResult {
        outcome: RunOutcome::Result(Box::new(res)),
        pane_id: None,
        closed_pane: false,
    }
}

fn claude_worker_guard_missing(main_root: &Path) -> Option<String> {
    let bee = main_root.join(".bee").join("bin").join("bee");
    let help = Command::new(&bee)
        .args(["hook", "--help"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    if !help.lines().any(|line| line.trim() == "worker-guard") {
        return Some(format!(
            "read-only run refused: {} does not carry the worker-guard hook, so a claude worker would run unguarded — FIX: refresh .bee/bin/bee with `bee onboard --apply`",
            bee.display()
        ));
    }
    let settings = main_root.join(".claude").join("settings.json");
    let wired = std::fs::read_to_string(&settings)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.get("hooks")?.get("PreToolUse")?.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|group| group.get("hooks").and_then(Value::as_array))
        .flatten()
        .filter_map(|hook| hook.get("command").and_then(Value::as_str))
        .any(|command| command.contains("hook worker-guard"));
    (!wired).then(|| {
        format!(
            "read-only run refused: {} has no PreToolUse hook running `hook worker-guard`, so a claude worker would run unguarded — FIX: run `bee onboard --apply`",
            settings.display()
        )
    })
}

fn spawn_title(argv: &[String]) -> Option<&str> {
    let at = argv.iter().position(|a| a == "--title")?;
    argv.get(at + 1).map(|t| t.trim()).filter(|t| !t.is_empty())
}

fn field_text<'a>(item: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| item.get(*k).and_then(Value::as_str))
}

fn named_agent_in_ls(listed: &str, title: &str) -> Option<String> {
    let doc = paseo::first_json_document(listed)?;
    let items = match &doc {
        Value::Array(items) => items,
        other => other.get("agents").or_else(|| other.get("Agents"))?.as_array()?,
    };
    items.iter().filter_map(Value::as_object).find_map(|item| {
        let name = field_text(item, &["name", "Name", "title", "Title"])?;
        let id = field_text(item, &["id", "Id", "agentId", "AgentId"])?;
        let archived = item.get("archived").and_then(Value::as_bool).unwrap_or(false)
            || field_text(item, &["status", "Status"]) == Some("archived");
        (!archived && !id.trim().is_empty() && name.trim() == title).then(|| id.to_string())
    })
}

fn adopted_agent_after_spawn_timeout(listed: &str, argv: &[String], error: &str) -> Option<String> {
    if !error.contains("timed out after") {
        return None;
    }
    named_agent_in_ls(listed, spawn_title(argv)?)
}

#[cfg(test)]
pub(super) fn execute_paseo(opts: &Options, spec: &PaseoSpec, cli: &dyn PaseoCli) -> ExecResult {
    execute_paseo_steered(opts, spec, cli, None)
}

fn execute_paseo_steered(
    opts: &Options,
    spec: &PaseoSpec,
    cli: &dyn PaseoCli,
    claude: Option<&dyn ClaudeCli>,
) -> ExecResult {
    let provider_is_pi = spec.provider.trim().eq_ignore_ascii_case("pi");
    let provider_is_claude = spec.provider.trim().eq_ignore_ascii_case("claude");
    if opts.read_only && !provider_is_pi && !provider_is_claude {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!(
                "read-only run refused: Paseo provider \"{}\" has no bee guard to keep the worker read-only — FIX: route this gather or advisor to a Paseo agent on provider pi or claude, the supported read-only Paseo providers",
                spec.provider
            )),
            pane_id: None,
            closed_pane: false,
        };
    }
    if opts.read_only && provider_is_claude
        && let Some(refusal) = claude_worker_guard_missing(&opts.main_root) {
            return ExecResult { outcome: RunOutcome::SpawnFailed(refusal), pane_id: None, closed_pane: false };
        }
    let bee_dir = opts.main_root.join(".bee");
    if !opts.dry_run {
        write_inbox_marker(&bee_dir, opts);
    }
    let files: Vec<String> = Vec::new();
    let brief_spec = BriefSpec {
        job_id: &opts.job_id,
        task: &opts.task,
        worktree_root: &opts.cwd,
        files: &files,
        bee_dir: &bee_dir,
        round: 1,
        expertise: &opts.expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&brief_spec);

    let mut job_value = serde_json::json!({
        "job_id": opts.job_id,
        "task": opts.task,
        "cwd": opts.cwd.display().to_string(),
        "round": 1,
        "idle_timeout_secs": opts.idle_timeout_secs,
        "ceiling_secs": opts.ceiling_secs,
        "close_always": opts.close_always,
        "created_at": chrono::Utc::now().to_rfc3339(),
        "base_sha": crate::verbs::detector::head_sha(&opts.cwd),
        "expertise": opts.expertise,
        "agent": opts.agent,
        "seat": opts.seat,
        "cell_id": opts.cell_id,
        "role": opts.role,
        "no_pane": opts.no_pane,
        "inbox_session": opts.inbox_session,
        "leader_session": resolve_leader_session(),
        "question_of": opts.question_of,
        "question_round": opts.question_round,
        "read_only": opts.read_only,
        "transport": "paseo",
    });
    if let (Value::Object(m), Some(session)) = (&mut job_value, &opts.claude_session) {
        m.insert("session_model".into(), Value::String(session.model.clone()));
        m.insert("session_effort".into(), session.effort.clone().map_or(Value::Null, Value::String));
    }
    stamp_feature(&mut job_value, opts.feature.as_deref());
    let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", job_file_path.display())),
            pane_id: None,
            closed_pane: false,
        };
    }

    if opts.dry_run {
        return ExecResult { outcome: RunOutcome::DryRun(brief), pane_id: None, closed_pane: false };
    }

    let brief_file = mailbox::brief_path(&bee_dir, &opts.job_id, 1);
    if let Err(e) = crate::fsutil::write_text_atomic(&brief_file, &brief) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", brief_file.display())),
            pane_id: None,
            closed_pane: false,
        };
    }
    let digest_file = mailbox::digest_path(&bee_dir, &opts.job_id, 1);
    let digest = mailbox::dispatch_digest(&opts.task, &files);
    if let Err(e) = crate::fsutil::write_text_atomic(&digest_file, &digest) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", digest_file.display())),
            pane_id: None,
            closed_pane: false,
        };
    }
    let pointer = mailbox::pointer_prompt(&brief_file);

    let cfg = read_main_config(&opts.main_root);
    let agent_env: BTreeMap<String, String> = cfg
        .get("herding")
        .and_then(|h| h.get("agents"))
        .or_else(|| cfg.get("agents"))
        .and_then(|a| a.get(opts.agent.as_deref().unwrap_or("")))
        .and_then(|entry| entry.get("env"))
        .and_then(Value::as_object)
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();

    let mut child_env = build_child_env(
        std::env::vars(),
        &thin_peer_env(&cfg, provider_is_claude, &agent_env),
        &opts.pane_env_passthrough,
        &opts.job_id,
    );
    if opts.read_only {
        child_env.insert("BEE_HERDING_READ_ONLY".to_string(), "1".to_string());
    }

    if spec.isolated_config && provider_is_pi {
        let home_buf = pi_home_dir();
        let home = home_buf.as_path();
        let agent_name = opts.agent.as_deref().unwrap_or("paseo");
        match super::pi_agent_dir::ensure_pi_agent_dir(&opts.main_root, agent_name, home) {
            Ok((dir, notes)) => {
                for note in notes {
                    eprintln!("{note}");
                }
                child_env.insert("PI_CODING_AGENT_DIR".to_string(), dir.display().to_string());
            }
            Err(e) => {
                return ExecResult {
                    outcome: RunOutcome::SpawnFailed(e),
                    pane_id: None,
                    closed_pane: false,
                };
            }
        }
    }

    let env_pairs = paseo_env_pairs(child_env);

    let version_output = cli.call(&["--version".to_string()]);
    let version_ok = match version_output {
        Ok(out) => paseo::version_at_least(&out, (0, 12, 0)),
        Err(_) => false,
    };
    if !version_ok {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(
                "paseo version 0.12.0 or newer required — FIX: install or update paseo (npm @getpaseo/cli 0.12.0+)".to_string(),
            ),
            pane_id: None,
            closed_pane: false,
        };
    }

    let workspace = match resolve_paseo_workspace(cli, &opts.main_root, &opts.cwd) {
        Ok(w) => w,
        Err(e) => {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(e),
                pane_id: None,
                closed_pane: false,
            };
        }
    };

    let agent_name = opts.agent.as_deref().unwrap_or("paseo");
    let mut argv = paseo::run_argv(
        spec,
        &opts.job_id,
        &opts.cwd.display().to_string(),
        &env_pairs,
        &pointer,
        agent_name,
        opts.cell_id.as_deref(),
        workspace.as_deref(),
    );
    if opts.claude_session.is_some()
        && let Some(at) = argv.iter().position(|a| a == "--title") {
            argv[at + 1] = cs::session_name(opts.cell_id.as_deref(), opts.seat.as_deref(), &opts.job_id);
        }
    let spawned_at_ms = now_ms();
    let run_res = cli.call_as_caller(&argv);
    let agent_id = match run_res {
        Ok(stdout) => match paseo::parse_run_agent_id(&stdout) {
            Ok(id) => id,
            Err(e) => {
                return ExecResult {
                    outcome: RunOutcome::SpawnFailed(format!("could not parse agent id: {e}")),
                    pane_id: None,
                    closed_pane: false,
                };
            }
        },
        Err(e) => {
            let label = format!("bee_job={}", opts.job_id);
            let agents_reply = cli.call(&paseo::ls_label_argv(&label));
            let adopted = agents_reply
                .as_deref()
                .ok()
                .and_then(|listed| adopted_agent_after_spawn_timeout(listed, &argv, &e));
            match adopted {
                Some(id) => {
                    eprintln!(
                        "bee herding run: paseo run timed out after the agent was created; supervising agent {id}"
                    );
                    id
                }
                None => {
                    let agent_id = agents_reply
                        .as_ref()
                        .ok()
                        .and_then(|out| paseo::parse_ls_agents_checked(out).or_else(|| Some(paseo::parse_ls_agents(out))))
                        .and_then(|agents| {
                            agents.into_iter().find(|(id, j, _)| !id.is_empty() && (j == &opts.job_id || j.is_empty() || j == &label))
                        })
                        .map(|(id, _, _)| id);
                    let agent_msg = agent_id.map(|id| format!(" — agent {id}")).unwrap_or_default();
                    let fix = match agents_reply {
                        Ok(_) => format!(
                            "check the provider and model that herding.agents.{agent_name} names in .bee/config.json"
                        ),
                        Err(_) => {
                            "start the daemon with paseo daemon start (npm @getpaseo/cli 0.12.0+)".to_string()
                        }
                    };
                    return ExecResult {
                        outcome: RunOutcome::SpawnFailed(format!("{e}{agent_msg} — FIX: {fix}")),
                        pane_id: None,
                        closed_pane: false,
                    };
                }
            }
        }
    };

    if let Value::Object(ref mut m) = job_value {
        m.insert("paseo_agent_id".into(), Value::String(agent_id.clone()));
        m.insert("kind".into(), Value::String(opts.agent.as_deref().unwrap_or("paseo").to_string()));
        if let Some(name) = claude
            .filter(|_| provider_is_claude)
            .and_then(|c| cs::steer_name_after_spawn(c, &opts.cwd, spawned_at_ms))
        {
            m.insert("steer_to".into(), Value::String(name));
        }
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not update {}: {e}", job_file_path.display())),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    let kind = opts.agent.as_deref().unwrap_or("paseo");
    record_dispatch(&opts.main_root, opts, kind, &agent_id);

    let silent_idle_occurred = std::cell::Cell::new(false);
    let started_at_ms = now_ms();
    let decision = wait_for_round_paseo(
        &bee_dir,
        &opts.job_id,
        &agent_id,
        1,
        started_at_ms,
        opts.idle_timeout_secs,
        opts.ceiling_secs,
        cli,
        Some(spec),
        &silent_idle_occurred,
        &paseo::paseo_command(&cfg),
    );

    let outcome = match decision {
        PollDecision::ResultReady => read_result_for_round(&bee_dir, &opts.job_id, 1),
        PollDecision::TimedOutIdle => {
            let generic = if silent_idle_occurred.get() {
                format!(
                    "herding: paseo agent {agent_id} went idle twice with no result for round 1 — agent kept for inspection: paseo logs {agent_id}"
                )
            } else {
                idle_timeout_message(opts.idle_timeout_secs)
            };
            RunOutcome::TimedOutIdle(diagnose_giveup_paseo(cli, &agent_id, generic))
        }
        PollDecision::TimedOutCeiling => {
            stop_after_ceiling(cli, &agent_id);
            eprintln!("{}", diagnose_giveup_paseo(cli, &agent_id, "bee herding run: paseo worker hit the ceiling, so the agent was stopped; pane kept for inspection".to_string()));
            RunOutcome::TimedOutCeiling
        }
        PollDecision::PausedLimit => RunOutcome::PausedLimit,
        PollDecision::Died { pid } => {
            eprintln!("{}", diagnose_giveup_paseo(cli, &agent_id, "bee herding run: paseo worker died; pane kept for inspection".to_string()));
            RunOutcome::Died { pid }
        }
        PollDecision::Blocked => {
            let generic = format!("herding: paseo agent {agent_id} blocked on permissions — agent kept for inspection: paseo logs {agent_id}");
            RunOutcome::PaneBlocked(diagnose_giveup_paseo(cli, &agent_id, generic))
        }
        PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
        PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
        PollDecision::Marked(mailbox::Mark::CancelPending) => unreachable!("cancel_pending never ends wait_for_round"),
        PollDecision::Continue => unreachable!("run_poll_loop only returns on a non-Continue decision"),
        PollDecision::ModelMismatch => RunOutcome::ModelMismatch(model_mismatch_refusal(&bee_dir, &opts.job_id, &agent_id)),
    };

    let closed_pane = handle_paseo_archive(cli, &agent_id, &outcome, opts.close_always);

    ExecResult {
        outcome,
        pane_id: Some(agent_id),
        closed_pane,
    }
}

const CLAUDE_SESSION_AGENTS_EVERY_TICKS: u32 = 10;

fn spawn_refused(message: String) -> ExecResult {
    ExecResult { outcome: RunOutcome::SpawnFailed(message), pane_id: None, closed_pane: false }
}

fn execute_session_model(
    opts: &Options,
    session: &ClaudeSessionSpec,
    claude: &dyn ClaudeCli,
    paseo_cli: &dyn PaseoCli,
) -> ExecResult {
    if !paseo::inside_paseo() {
        return execute_claude_session(opts, session, claude);
    }
    let spec = PaseoSpec {
        provider: "claude".to_string(),
        model: Some(session.model.clone()),
        thinking: session.effort.clone(),
        mode: Some("bypassPermissions".to_string()),
        isolated_config: false,
    };
    execute_paseo_steered(opts, &spec, paseo_cli, Some(claude))
}

fn execute_claude_session(opts: &Options, session: &ClaudeSessionSpec, cli: &dyn ClaudeCli) -> ExecResult {
    execute_claude_session_paced(opts, session, cli, POLL_INTERVAL, CLAUDE_SESSION_AGENTS_EVERY_TICKS)
}

fn execute_claude_session_paced(
    opts: &Options,
    session: &ClaudeSessionSpec,
    cli: &dyn ClaudeCli,
    poll_interval: Duration,
    agents_every_ticks: u32,
) -> ExecResult {
    if opts.read_only
        && let Some(refusal) = claude_worker_guard_missing(&opts.main_root) {
            return spawn_refused(refusal);
        }
    let bee_dir = opts.main_root.join(".bee");
    if !opts.dry_run {
        write_inbox_marker(&bee_dir, opts);
    }
    let files: Vec<String> = Vec::new();
    let brief_spec = BriefSpec {
        job_id: &opts.job_id,
        task: &opts.task,
        worktree_root: &opts.cwd,
        files: &files,
        bee_dir: &bee_dir,
        round: 1,
        expertise: &opts.expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&brief_spec);

    let mut job_value = serde_json::json!({
        "job_id": opts.job_id,
        "task": opts.task,
        "cwd": opts.cwd.display().to_string(),
        "round": 1,
        "idle_timeout_secs": opts.idle_timeout_secs,
        "ceiling_secs": opts.ceiling_secs,
        "close_always": opts.close_always,
        "created_at": chrono::Utc::now().to_rfc3339(),
        "base_sha": crate::verbs::detector::head_sha(&opts.cwd),
        "expertise": opts.expertise,
        "agent": opts.agent,
        "seat": opts.seat,
        "cell_id": opts.cell_id,
        "role": opts.role,
        "no_pane": opts.no_pane,
        "inbox_session": opts.inbox_session,
        "leader_session": resolve_leader_session(),
        "question_of": opts.question_of,
        "question_round": opts.question_round,
        "read_only": opts.read_only,
        "transport": "claude-session",
        "session_model": session.model,
        "session_effort": session.effort,
    });
    stamp_feature(&mut job_value, opts.feature.as_deref());
    let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return spawn_refused(format!("could not write {}: {e}", job_file_path.display()));
    }

    if opts.dry_run {
        return ExecResult { outcome: RunOutcome::DryRun(brief), pane_id: None, closed_pane: false };
    }

    let brief_file = mailbox::brief_path(&bee_dir, &opts.job_id, 1);
    if let Err(e) = crate::fsutil::write_text_atomic(&brief_file, &brief) {
        return spawn_refused(format!("could not write {}: {e}", brief_file.display()));
    }
    let digest_file = mailbox::digest_path(&bee_dir, &opts.job_id, 1);
    let digest = mailbox::dispatch_digest(&opts.task, &files);
    if let Err(e) = crate::fsutil::write_text_atomic(&digest_file, &digest) {
        return spawn_refused(format!("could not write {}: {e}", digest_file.display()));
    }
    let pointer = mailbox::pointer_prompt(&brief_file);

    let main_cfg = read_main_config(&opts.main_root);
    let session_env = thin_peer_env(&main_cfg, true, &BTreeMap::new());
    let mut child_env = build_child_env(std::env::vars(), &session_env, &opts.pane_env_passthrough, &opts.job_id);
    if opts.read_only {
        child_env.insert("BEE_HERDING_READ_ONLY".to_string(), "1".to_string());
    }
    let mut settings_env: BTreeMap<String, String> = ["BEE_HERDING_WORKER", "BEE_HERDING_JOB_ID", "BEE_HERDING_READ_ONLY"]
        .iter()
        .filter_map(|k| child_env.get(*k).map(|v| (k.to_string(), v.clone())))
        .collect();
    settings_env.extend(opts.pane_env_passthrough.clone());
    let spawn_env: BTreeMap<String, String> = paseo_env_pairs(child_env).into_iter().collect();

    let planned_name = cs::session_name(opts.cell_id.as_deref(), opts.seat.as_deref(), &opts.job_id);
    let argv = cs::spawn_argv(
        &planned_name,
        &session.model,
        session.effort.as_deref(),
        &cs::settings_json(&settings_env),
        crate::hooks::thin_peer_switch_on(&main_cfg),
        &pointer,
    );
    let (session_id, listed_name) = match cli.spawn(&argv, &opts.cwd, &spawn_env).and_then(|out| cs::parse_backgrounded(&out)) {
        Ok(parsed) => parsed,
        Err(e) => {
            return spawn_refused(format!(
                "could not start the claude session: {e} — FIX: check that `claude` runs, is logged in, and accepts the model \"{}\" (herding.claude_command names another binary)",
                session.model
            ));
        }
    };
    let steer_to = if listed_name.is_empty() { planned_name } else { listed_name };

    if let Value::Object(ref mut m) = job_value {
        m.insert("session_id".into(), Value::String(session_id.clone()));
        m.insert("steer_to".into(), Value::String(steer_to.clone()));
        m.insert("kind".into(), Value::String("claude-session".to_string()));
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        stop_claude_session(cli, &session_id);
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not update {}: {e}", job_file_path.display())),
            pane_id: Some(session_id),
            closed_pane: true,
        };
    }
    record_dispatch(&opts.main_root, opts, "claude-session", &session_id);

    let decision = wait_for_round_claude(
        &bee_dir,
        &opts.job_id,
        &session_id,
        now_ms(),
        opts.idle_timeout_secs,
        opts.ceiling_secs,
        cli,
        poll_interval,
        agents_every_ticks,
        std::thread::sleep,
        now_ms,
    );

    write_job_usage(
        &bee_dir,
        &opts.job_id,
        claude_session_usage(&session_id, &crate::hooks::session_close::claude_projects_root()),
    );

    let outcome = match decision {
        PollDecision::ResultReady => read_result_for_round(&bee_dir, &opts.job_id, 1),
        PollDecision::TimedOutIdle => RunOutcome::TimedOutIdle(format!(
            "herding: claude session {session_id} ({steer_to}) went idle with no result for round 1 (idle twice, or no heartbeat for {}s) — session stopped",
            opts.idle_timeout_secs
        )),
        PollDecision::TimedOutCeiling => {
            eprintln!("bee herding run: claude session {session_id} ({steer_to}) hit the ceiling, so it was stopped");
            RunOutcome::TimedOutCeiling
        }
        PollDecision::Died { pid } => {
            eprintln!("bee herding run: claude session {session_id} ({steer_to}) is no longer running — see claude agents --json --all");
            RunOutcome::Died { pid }
        }
        PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
        PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
        PollDecision::Marked(mailbox::Mark::CancelPending)
        | PollDecision::Continue
        | PollDecision::Blocked
        | PollDecision::PausedLimit
        | PollDecision::ModelMismatch => unreachable!("the claude session poll never ends on this decision"),
    };

    let closed = if matches!(outcome, RunOutcome::Died { .. }) { false } else { stop_claude_session(cli, &session_id) };
    ExecResult { outcome, pane_id: Some(session_id), closed_pane: closed }
}

fn stop_claude_session(cli: &dyn ClaudeCli, session_id: &str) -> bool {
    match cli.call(&cs::stop_argv(session_id)) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("bee herding run: could not stop claude session {session_id}: {e}");
            false
        }
    }
}

fn wait_for_round_claude(
    bee_dir: &Path,
    job_id: &str,
    session_id: &str,
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    cli: &dyn ClaudeCli,
    poll_interval: Duration,
    agents_every_ticks: u32,
    sleep: impl FnMut(Duration),
    now: impl FnMut() -> i64,
) -> PollDecision {
    let log_file_path = mailbox::log_path(bee_dir, job_id);
    let ack_file_path = mailbox::ack_path(bee_dir, job_id, 1);
    let mailbox_path = mailbox::mailbox_dir(bee_dir, job_id);
    let mut last_log_mtime: Option<std::time::SystemTime> = None;
    let mut last_ack_mtime: Option<std::time::SystemTime> = None;
    let mut watch = cs::Watch::default();
    let mut ticks: u32 = 0;
    run_poll_loop(
        started_at_ms,
        idle_timeout_secs,
        ceiling_secs,
        poll_interval,
        |_heartbeat_already_stale| {
            let result_ready = std::fs::read_dir(&mailbox_path)
                .ok()
                .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect::<Vec<_>>())
                .and_then(|names| mailbox::latest_result_round(&names))
                .is_some_and(|round| round >= 1);
            let mut tick = PollTick {
                result_ready,
                heartbeat_fresh: false,
                pane_text: None,
                liveness: None,
                blocked: false,
                mark: mailbox::read_mark(bee_dir, job_id).map(|(mark, _)| mark),
                silent_idle: false,
            };
            if result_ready {
                return tick;
            }
            for (path, last) in [(&log_file_path, &mut last_log_mtime), (&ack_file_path, &mut last_ack_mtime)] {
                if let Some(modified) = std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
                    && last.is_none_or(|prev| modified > prev) {
                        *last = Some(modified);
                        tick.heartbeat_fresh = true;
                    }
            }
            let query = ticks.is_multiple_of(agents_every_ticks.max(1));
            ticks = ticks.saturating_add(1);
            if query {
                let listed = cli.call(&cs::agents_argv()).ok();
                let signals = watch.observe(cs::seen_in(listed.as_deref(), session_id));
                tick.heartbeat_fresh |= signals.working;
                tick.silent_idle = signals.silent_idle;
                tick.liveness = Some(if signals.gone {
                    Liveness::Absent
                } else if signals.unknown {
                    Liveness::Unknown
                } else {
                    Liveness::Alive { pid: 0 }
                });
            }
            tick
        },
        sleep,
        now,
    )
}

fn diagnose_giveup_paseo(
    cli: &dyn PaseoCli,
    agent_id: &str,
    generic: String,
) -> String {
    let replaced = generic.replace("pane kept for inspection", &format!("agent kept for inspection: paseo logs {agent_id}"));
    let args = paseo::logs_tail_argv(agent_id, 40, None);
    match cli.call(&args) {
        Ok(out) if !out.trim().is_empty() => {
            format!("{replaced}\n{}", out.trim_end_matches('\n'))
        }
        _ => replaced,
    }
}

fn handle_paseo_archive(
    cli: &dyn PaseoCli,
    agent_id: &str,
    outcome: &RunOutcome,
    close_always: bool,
) -> bool {
    let valid_result = matches!(outcome, RunOutcome::Result(_));
    let is_question = matches!(outcome, RunOutcome::Result(r) if r.status == MailboxStatus::Question);
    let is_own_agent = std::env::var("PASEO_AGENT_ID")
        .map(|own| own.trim() == agent_id.trim())
        .unwrap_or(false);

    let refused = matches!(outcome, RunOutcome::ModelMismatch(_));
    let should_archive =
        should_close_pane(valid_result, close_always) && !is_own_agent && !is_question && !refused;

    if should_archive {
        let archive_args = paseo::archive_argv(agent_id);
        match cli.call(&archive_args) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("bee herding run: could not archive paseo agent {agent_id}: {e}");
                false
            }
        }
    } else if is_question {
        eprintln!("bee herding run: keeping paseo agent {agent_id} for the answer");
        false
    } else {
        eprintln!("bee herding run: agent kept for inspection: paseo logs {agent_id}");
        false
    }
}

pub(super) fn execute_continue_paseo(opts: &Options, cli: &dyn PaseoCli) -> ExecResult {
    let bee_dir = opts.main_root.join(".bee");
    let job_id = &opts.job_id;
    let mailbox_path = mailbox::mailbox_dir(&bee_dir, job_id);
    let job_file_path = mailbox::job_path(&bee_dir, job_id);

    let mut job_value: Value = match std::fs::read_to_string(&job_file_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
    {
        Some(v) => v,
        None => {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(format!(
                    "job \"{job_id}\" has no readable job.json — FIX: run bee herding run to start a fresh job"
                )),
                pane_id: None,
                closed_pane: false,
            };
        }
    };

    let transport = job_value.get("transport").and_then(Value::as_str);
    if transport != Some("paseo") {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!(
                "job \"{job_id}\" transport is not paseo — FIX: run bee herding run --continue without paseo transport"
            )),
            pane_id: None,
            closed_pane: false,
        };
    }

    let agent_id = match job_value
        .get("paseo_agent_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    {
        Some(id) => id.to_string(),
        None => {
            return ExecResult {
                outcome: RunOutcome::SpawnFailed(format!(
                    "job \"{job_id}\" missing paseo_agent_id in job.json — FIX: run bee herding run --job-id to start a fresh job"
                )),
                pane_id: None,
                closed_pane: false,
            };
        }
    };

    let version_output = cli.call(&["--version".to_string()]);
    let version_ok = match version_output {
        Ok(out) => paseo::version_at_least(&out, (0, 12, 0)),
        Err(_) => false,
    };
    if !version_ok {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(
                "paseo version 0.12.0 or newer required — FIX: install or update paseo (npm @getpaseo/cli 0.12.0+)".to_string(),
            ),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    let inspect_out = cli.call(&paseo::inspect_argv(&agent_id));
    let is_idle = match inspect_out {
        Ok(ref out) => paseo::parse_inspect(out) == Some(PaseoState::Idle),
        Err(_) => false,
    };
    if !is_idle {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!(
                "paseo agent {agent_id} is not idle — FIX: wait for it to finish, then run bee herding run --continue {job_id}"
            )),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    if let Some((mark, _)) = mailbox::read_mark(&bee_dir, job_id) {
        match mark {
            mailbox::Mark::Cancelled | mailbox::Mark::CancelPending => {
                return ExecResult {
                    outcome: RunOutcome::ContinueRefused(ContinueRefusal::Cancelled {
                        job_id: job_id.clone(),
                        mark,
                    }),
                    pane_id: Some(agent_id),
                    closed_pane: false,
                };
            }
            mailbox::Mark::Interrupted => {
                if let Err(e) = mailbox::clear_mark(&bee_dir, job_id) {
                    eprintln!("bee herding run --continue: could not clear mark for {job_id}: {e}");
                }
                if let Value::Object(ref mut m) = job_value {
                    m.remove("mark");
                    m.remove("mark_reason");
                    m.remove("mark_at");
                }
            }
        }
    }

    let entries: Vec<String> = match std::fs::read_dir(&mailbox_path) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect(),
        Err(_) => {
            return ExecResult {
                outcome: RunOutcome::ContinueRefused(ContinueRefusal::JobDirMissing { job_id: job_id.clone() }),
                pane_id: Some(agent_id),
                closed_pane: false,
            };
        }
    };

    let prior_round = match mailbox::latest_result_round(&entries) {
        Some(r) => r,
        None => {
            return ExecResult {
                outcome: RunOutcome::ContinueRefused(ContinueRefusal::NoPriorResult { job_id: job_id.clone() }),
                pane_id: Some(agent_id),
                closed_pane: false,
            };
        }
    };
    let next_round = prior_round + 1;

    let worktree_root = job_value
        .get("cwd")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_else(|| opts.cwd.clone());

    let recorded_expertise: Vec<ExpertiseEntry> = match job_value.get("expertise") {
        Some(val) => serde_json::from_value(val.clone()).unwrap_or_default(),
        None => Vec::new(),
    };
    let expertise = if opts.has_explicit_expertise {
        opts.expertise.clone()
    } else {
        recorded_expertise
    };

    let files: Vec<String> = Vec::new();
    let spec = BriefSpec {
        job_id,
        task: &opts.task,
        worktree_root: &worktree_root,
        files: &files,
        bee_dir: &bee_dir,
        round: next_round,
        expertise: &expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&spec);

    if opts.dry_run {
        return ExecResult {
            outcome: RunOutcome::DryRun(brief),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    if !opts.dry_run {
        write_inbox_marker(&bee_dir, opts);
    }

    let brief_file = mailbox::brief_path(&bee_dir, job_id, next_round);
    if let Err(e) = crate::fsutil::write_text_atomic(&brief_file, &brief) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", brief_file.display())),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }
    let digest_file = mailbox::digest_path(&bee_dir, job_id, next_round);
    let digest = mailbox::dispatch_digest(&opts.task, &files);
    if let Err(e) = crate::fsutil::write_text_atomic(&digest_file, &digest) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", digest_file.display())),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }
    let pointer = mailbox::pointer_prompt(&brief_file);

    let send_args = paseo::send_argv(&agent_id, &pointer);
    if let Err(e) = cli.call(&send_args) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not send to paseo agent {agent_id}: {e}")),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    if let Value::Object(ref mut m) = job_value {
        m.insert("round".into(), serde_json::json!(next_round));
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &job_value) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not update {}: {e}", job_file_path.display())),
            pane_id: Some(agent_id),
            closed_pane: false,
        };
    }

    let kind = job_value.get("kind").or_else(|| job_value.get("agent")).and_then(Value::as_str).unwrap_or("paseo");
    record_dispatch(&opts.main_root, opts, kind, &agent_id);

    let main_cfg = read_main_config(&opts.main_root);
    let agent_name = opts
        .agent
        .as_deref()
        .or_else(|| job_value.get("agent").and_then(Value::as_str))
        .or_else(|| job_value.get("kind").and_then(Value::as_str))
        .unwrap_or(kind);
    let continue_spec = PaseoSpec::from_config(&main_cfg, agent_name).and_then(Result::ok);
    let silent_idle_occurred = std::cell::Cell::new(false);

    let started_at_ms = now_ms();
    let decision = wait_for_round_paseo(
        &bee_dir,
        job_id,
        &agent_id,
        next_round,
        started_at_ms,
        opts.idle_timeout_secs,
        opts.ceiling_secs,
        cli,
        continue_spec.as_ref(),
        &silent_idle_occurred,
        &paseo::paseo_command(&main_cfg),
    );

    let outcome = match decision {
        PollDecision::ResultReady => read_result_for_round(&bee_dir, job_id, next_round),
        PollDecision::TimedOutIdle => {
            let generic = if silent_idle_occurred.get() {
                format!(
                    "herding: paseo agent {agent_id} went idle twice with no result for round {next_round} — agent kept for inspection: paseo logs {agent_id}"
                )
            } else {
                idle_timeout_message(opts.idle_timeout_secs)
            };
            RunOutcome::TimedOutIdle(diagnose_giveup_paseo(cli, &agent_id, generic))
        }
        PollDecision::TimedOutCeiling => {
            stop_after_ceiling(cli, &agent_id);
            eprintln!("{}", diagnose_giveup_paseo(cli, &agent_id, "bee herding run: paseo worker hit the ceiling, so the agent was stopped; pane kept for inspection".to_string()));
            RunOutcome::TimedOutCeiling
        }
        PollDecision::PausedLimit => RunOutcome::PausedLimit,
        PollDecision::Died { pid } => {
            eprintln!("{}", diagnose_giveup_paseo(cli, &agent_id, "bee herding run: paseo worker died; pane kept for inspection".to_string()));
            RunOutcome::Died { pid }
        }
        PollDecision::Blocked => {
            let generic = format!("herding: paseo agent {agent_id} blocked on permissions — agent kept for inspection: paseo logs {agent_id}");
            RunOutcome::PaneBlocked(diagnose_giveup_paseo(cli, &agent_id, generic))
        }
        PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
        PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
        PollDecision::Marked(mailbox::Mark::CancelPending) => unreachable!("cancel_pending never ends wait_for_round"),
        PollDecision::Continue => unreachable!("run_poll_loop only returns on a non-Continue decision"),
        PollDecision::ModelMismatch => RunOutcome::ModelMismatch(model_mismatch_refusal(&bee_dir, job_id, &agent_id)),
    };

    let closed_pane = handle_paseo_archive(cli, &agent_id, &outcome, opts.close_always);

    ExecResult {
        outcome,
        pane_id: Some(agent_id),
        closed_pane,
    }
}

fn claude_alias_names(alias: &str, observed: &str) -> bool {
    let (family, suffix) = alias.split_once('[').unwrap_or((alias, ""));
    let (obs_id, obs_suffix) = observed.split_once('[').unwrap_or((observed, ""));
    ["opus", "sonnet", "haiku", "fable"].contains(&family)
        && suffix == obs_suffix
        && obs_id.strip_prefix(&format!("claude-{family}-")).is_some_and(|version| !version.is_empty())
}

fn record_observed_model(
    bee_dir: &Path,
    job_id: &str,
    agent_id: &str,
    info: &paseo::PaseoInspect,
    spec: Option<&PaseoSpec>,
) -> bool {
    let obs_model_str = info.model.clone().unwrap_or_else(|| "unverified".to_string());
    let obs_thinking_str = info.thinking.clone().unwrap_or_else(|| "unverified".to_string());

    let cfg_model = spec.and_then(|s| s.model.as_deref());
    let cfg_thinking = spec.and_then(|s| s.thinking.as_deref());

    let model_matches = match (cfg_model, info.model.as_deref()) {
        (Some(cfg), Some(obs)) => {
            cfg == obs
                || obs.ends_with(&format!("/{cfg}"))
                || cfg.ends_with(&format!("/{obs}"))
                || claude_alias_names(cfg, obs)
        }
        _ => true,
    };

    let thinking_matches = match (cfg_thinking, info.thinking.as_deref()) {
        (Some(cfg), Some(obs)) => cfg.eq_ignore_ascii_case(obs),
        _ => true,
    };

    let is_mismatch = !model_matches || !thinking_matches;

    if is_mismatch {
        let disp_obs_m = info.model.as_deref().unwrap_or("unverified");
        let disp_obs_t = info.thinking.as_deref().unwrap_or("unverified");
        let disp_cfg_m = cfg_model.unwrap_or("unverified");
        let disp_cfg_t = cfg_thinking.unwrap_or("unverified");
        eprintln!(
            "herding: paseo agent {agent_id} runs model {disp_obs_m} (thinking {disp_obs_t}), configured {disp_cfg_m} (thinking {disp_cfg_t})"
        );
    }

    let job_path = mailbox::job_path(bee_dir, job_id);
    if let crate::fsutil::ReadJson::Parsed(Value::Object(mut map)) = crate::fsutil::read_json(&job_path)
        && !map.contains_key("paseo_model_observed") {
            map.insert("paseo_model_observed".into(), Value::String(obs_model_str));
            map.insert("paseo_thinking_observed".into(), Value::String(obs_thinking_str));
            map.insert("paseo_mode_observed".into(), info.mode.clone().map_or(Value::Null, Value::String));
            if is_mismatch {
                map.insert("paseo_model_mismatch".into(), Value::Bool(true));
                map.insert("paseo_model_configured".into(), cfg_model.map_or(Value::Null, Value::from));
                map.insert("paseo_thinking_configured".into(), cfg_thinking.map_or(Value::Null, Value::from));
            }
            let _ = crate::fsutil::write_json_atomic(&job_path, &Value::Object(map));
        }
    is_mismatch
}

fn recorded_model_mismatch(bee_dir: &Path, job_id: &str) -> Option<Value> {
    let crate::fsutil::ReadJson::Parsed(job) = crate::fsutil::read_json(&mailbox::job_path(bee_dir, job_id)) else {
        return None;
    };
    if job.get("paseo_model_mismatch") != Some(&Value::Bool(true)) {
        return None;
    }
    let pair = |model: &str, thinking: &str| {
        serde_json::json!({
            "model": job.get(model).cloned().unwrap_or(Value::Null),
            "thinking": job.get(thinking).cloned().unwrap_or(Value::Null),
        })
    };
    Some(serde_json::json!({
        "configured": pair("paseo_model_configured", "paseo_thinking_configured"),
        "observed": pair("paseo_model_observed", "paseo_thinking_observed"),
    }))
}

fn model_mismatch_refusal(bee_dir: &Path, job_id: &str, agent_id: &str) -> String {
    let mismatch = recorded_model_mismatch(bee_dir, job_id).unwrap_or(Value::Null);
    let at = |side: &str, key: &str| {
        mismatch.pointer(&format!("/{side}/{key}")).and_then(Value::as_str).unwrap_or("unverified").to_string()
    };
    format!(
        "herding: paseo agent {agent_id} runs model {} (thinking {}), configured {} (thinking {}); herding.paseo.on_model_mismatch is refuse, so the agent was stopped and the run refused. FIX: point the agent's paseo block at the model that runs, or set herding.paseo.on_model_mismatch to warn",
        at("observed", "model"),
        at("observed", "thinking"),
        at("configured", "model"),
        at("configured", "thinking"),
    )
}

fn stop_after_ceiling(cli: &dyn PaseoCli, agent_id: &str) {
    if let Err(e) = cli.call(&paseo::stop_argv(agent_id)) {
        eprintln!("herding: could not stop paseo agent {agent_id} after it hit the ceiling: {e}");
    }
}

fn stop_for_model_mismatch(cli: &dyn PaseoCli, agent_id: &str) -> PollTick {
    if let Err(e) = cli.call(&paseo::stop_argv(agent_id)) {
        eprintln!("herding: could not stop paseo agent {agent_id} after a model mismatch: {e}");
    }
    PollTick {
        result_ready: false,
        heartbeat_fresh: false,
        pane_text: None,
        liveness: None,
        blocked: true,
        mark: None,
        silent_idle: false,
    }
}

pub trait WaitSource {
    fn arm(&mut self, timeout_secs: u64);
    fn poll(&mut self) -> Option<paseo::WaitStatus>;
    fn cancel(&mut self);
}

pub struct RealWaitSource {
    command: String,
    agent_id: String,
    child: Option<std::process::Child>,
    spawn_failed: bool,
}

impl RealWaitSource {
    pub fn new(command: impl Into<String>, agent_id: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            agent_id: agent_id.into(),
            child: None,
            spawn_failed: false,
        }
    }
}

impl WaitSource for RealWaitSource {
    fn arm(&mut self, timeout_secs: u64) {
        self.cancel();
        let argv = paseo::wait_argv(&self.agent_id, timeout_secs);
        match paseo::scrubbed_command(&self.command)
            .args(&argv)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
        {
            Ok(child) => {
                self.child = Some(child);
                self.spawn_failed = false;
            }
            Err(_) => {
                self.child = None;
                self.spawn_failed = true;
            }
        }
    }

    fn poll(&mut self) -> Option<paseo::WaitStatus> {
        if self.spawn_failed {
            self.spawn_failed = false;
            return Some(paseo::WaitStatus::Error);
        }
        let child = self.child.as_mut()?;
        match child.try_wait() {
            Ok(Some(_status)) => {
                let mut child = self.child.take().unwrap();
                let mut stdout = Vec::new();
                if let Some(mut out) = child.stdout.take() {
                    let _ = std::io::Read::read_to_end(&mut out, &mut stdout);
                }
                let _ = child.wait();
                let stdout_str = String::from_utf8_lossy(&stdout);
                paseo::parse_wait(&stdout_str).or(Some(paseo::WaitStatus::Error))
            }
            Ok(None) => None,
            Err(_) => {
                self.cancel();
                Some(paseo::WaitStatus::Error)
            }
        }
    }

    fn cancel(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.spawn_failed = false;
    }
}

impl Drop for RealWaitSource {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
thread_local! {
    static TEST_PI_HOME: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

fn pi_home_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(home) = TEST_PI_HOME.with(|h| h.borrow().clone()) {
        return home;
    }
    PathBuf::from(
        std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_default(),
    )
}

fn wait_for_round_paseo(
    bee_dir: &Path,
    job_id: &str,
    agent_id: &str,
    min_round: u32,
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    cli: &dyn PaseoCli,
    spec: Option<&PaseoSpec>,
    silent_idle_occurred: &std::cell::Cell<bool>,
    cmd: &str,
) -> PollDecision {
    let mut wait_source = RealWaitSource::new(cmd, agent_id);
    let decision = wait_for_round_paseo_driven(
        bee_dir,
        job_id,
        agent_id,
        min_round,
        started_at_ms,
        idle_timeout_secs,
        ceiling_secs,
        cli,
        spec,
        silent_idle_occurred,
        &mut wait_source,
        POLL_INTERVAL,
        std::thread::sleep,
        now_ms,
    );
    let home = super::paseo_state::resolve_home(cmd);
    record_round_usage(
        bee_dir,
        job_id,
        agent_id,
        cli,
        spec.map(|s| s.provider.as_str()),
        home.as_deref(),
        &crate::hooks::session_close::claude_projects_root(),
    );
    decision
}

fn wait_for_round_paseo_driven(
    bee_dir: &Path,
    job_id: &str,
    agent_id: &str,
    min_round: u32,
    started_at_ms: i64,
    idle_timeout_secs: u64,
    ceiling_secs: u64,
    cli: &dyn PaseoCli,
    spec: Option<&PaseoSpec>,
    silent_idle_occurred: &std::cell::Cell<bool>,
    wait_source: &mut dyn WaitSource,
    poll_interval: Duration,
    sleep: impl FnMut(Duration),
    now: impl FnMut() -> i64,
) -> PollDecision {
    struct WaitCancelGuard<'a>(&'a mut dyn WaitSource);
    impl<'a> Drop for WaitCancelGuard<'a> {
        fn drop(&mut self) {
            self.0.cancel();
        }
    }
    let cancel_guard = WaitCancelGuard(wait_source);

    let log_file_path = mailbox::log_path(bee_dir, job_id);
    let ack_file_path = mailbox::ack_path(bee_dir, job_id, min_round);
    let mailbox_path = mailbox::mailbox_dir(bee_dir, job_id);
    let mut last_log_mtime: Option<std::time::SystemTime> = None;
    let mut last_ack_mtime: Option<std::time::SystemTime> = None;
    let mut last_inspect_ms: Option<i64> = None;
    let mut seen_working = false;
    let mut nudge_sent = false;
    let mut nudge_sent_at_ms: Option<i64> = None;
    let mut model_recorded = false;
    let mut model_refused = false;
    let refuse_mismatch =
        paseo::refuses_model_mismatch(&read_main_config(bee_dir.parent().unwrap_or(bee_dir)));
    let mut last_inspect_full: Option<paseo::PaseoInspect> = None;

    let mut wait_active = false;
    let mut wait_deadline_ms: Option<i64> = None;
    let mut last_wait_returned_at_ms: Option<i64> = None;
    let mut is_blocked = false;
    let mut in_error_fallback = false;
    let mut can_rearm = false;
    let mut last_heartbeat_ms = started_at_ms;
    let mut post_spawn_inspect_done = false;

    let current_time = std::rc::Rc::new(std::cell::Cell::new(started_at_ms));
    let current_time_for_loop = current_time.clone();
    let mut now = now;
    let now_for_loop = move || {
        let t = now();
        current_time_for_loop.set(t);
        t
    };

    let decision = run_poll_loop(
        started_at_ms,
        idle_timeout_secs,
        ceiling_secs,
        poll_interval,
        |_heartbeat_already_stale| {
            let current_time_ms = current_time.get();

            let result_ready = std::fs::read_dir(&mailbox_path)
                .ok()
                .map(|rd| {
                    rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                        .collect::<Vec<_>>()
                })
                .and_then(|names| mailbox::latest_result_round(&names))
                .is_some_and(|round| round >= min_round);

            let mut heartbeat_fresh = false;
            if let Ok(meta) = std::fs::metadata(&log_file_path)
                && let Ok(modified) = meta.modified()
                    && last_log_mtime.is_none_or(|prev| modified > prev) {
                        last_log_mtime = Some(modified);
                        heartbeat_fresh = true;
                    }
            if let Ok(meta) = std::fs::metadata(&ack_file_path)
                && let Ok(modified) = meta.modified()
                    && last_ack_mtime.is_none_or(|prev| modified > prev) {
                        last_ack_mtime = Some(modified);
                        heartbeat_fresh = true;
                    }
            if heartbeat_fresh {
                last_heartbeat_ms = current_time_ms;
            }

            let mut liveness = None;
            let mut silent_idle = false;

            if !post_spawn_inspect_done {
                post_spawn_inspect_done = true;
                last_inspect_ms = Some(current_time_ms);
                let inspect_args = paseo::inspect_argv(agent_id);
                let inspect_res = cli.call(&inspect_args);
                let inspect_full = inspect_res.ok().and_then(|out| paseo::parse_inspect_full(&out));
                if inspect_full.is_some() {
                    last_inspect_full = inspect_full.clone();
                }

                if !model_recorded
                    && let Some(ref info) = inspect_full
                        && (info.model.is_some() || info.thinking.is_some()) {
                            model_recorded = true;
                            if record_observed_model(bee_dir, job_id, agent_id, info, spec)
                                && refuse_mismatch
                                && !result_ready
                            {
                                model_refused = true;
                                return stop_for_model_mismatch(cli, agent_id);
                            }
                        }

                let paseo_state = inspect_full.as_ref().and_then(|i| i.state);
                match paseo_state {
                    Some(PaseoState::Working) => {
                        seen_working = true;
                        heartbeat_fresh = true;
                        last_heartbeat_ms = current_time_ms;
                        liveness = Some(Liveness::Alive { pid: 0 });
                        can_rearm = true;
                    }
                    Some(PaseoState::Idle) => {
                        liveness = Some(Liveness::Alive { pid: 0 });
                        can_rearm = true;
                    }
                    Some(PaseoState::Blocked) => {
                        is_blocked = true;
                        liveness = Some(Liveness::Alive { pid: 0 });
                    }
                    Some(PaseoState::Dead) => {
                        in_error_fallback = true;
                        liveness = Some(Liveness::Absent);
                    }
                    None => {
                        liveness = Some(Liveness::Unknown);
                        can_rearm = true;
                    }
                }

                if !is_blocked && !in_error_fallback {
                    let elapsed_idle = (current_time_ms.saturating_sub(last_heartbeat_ms) / 1000) as u64;
                    let remaining_idle = idle_timeout_secs.saturating_sub(elapsed_idle);
                    let wait_timeout = 60.min(remaining_idle.max(1));
                    cancel_guard.0.cancel();
                    cancel_guard.0.arm(wait_timeout);
                    wait_active = true;
                    wait_deadline_ms = Some(
                        current_time_ms + (wait_timeout as i64 + WAIT_DEADLINE_GRACE_SECS as i64) * 1000,
                    );
                    can_rearm = false;
                }
            } else if is_blocked || in_error_fallback {
                let should_inspect = match last_inspect_ms {
                    None => true,
                    Some(t) => current_time_ms.saturating_sub(t) >= 3000,
                };
                if should_inspect {
                    last_inspect_ms = Some(current_time_ms);
                    let inspect_args = paseo::inspect_argv(agent_id);
                    let inspect_res = cli.call(&inspect_args);
                    let inspect_full = inspect_res.ok().and_then(|out| paseo::parse_inspect_full(&out));
                    if inspect_full.is_some() {
                        last_inspect_full = inspect_full.clone();
                    }

                    if !model_recorded
                        && let Some(ref info) = inspect_full
                            && (info.model.is_some() || info.thinking.is_some()) {
                                model_recorded = true;
                                if record_observed_model(bee_dir, job_id, agent_id, info, spec)
                                    && refuse_mismatch
                                    && !result_ready
                                {
                                    model_refused = true;
                                    return stop_for_model_mismatch(cli, agent_id);
                                }
                            }

                    let paseo_state = inspect_full.as_ref().and_then(|i| i.state);
                    match paseo_state {
                        Some(PaseoState::Working) => {
                            is_blocked = false;
                            in_error_fallback = false;
                            seen_working = true;
                            heartbeat_fresh = true;
                            last_heartbeat_ms = current_time_ms;
                            liveness = Some(Liveness::Alive { pid: 0 });
                            can_rearm = true;
                            last_wait_returned_at_ms = Some(current_time_ms);
                        }
                        Some(PaseoState::Idle) => {
                            is_blocked = false;
                            in_error_fallback = false;
                            liveness = Some(Liveness::Alive { pid: 0 });
                            if seen_working && !result_ready {
                                if !nudge_sent {
                                    nudge_sent = true;
                                    nudge_sent_at_ms = Some(current_time_ms);
                                    let b_path = mailbox::brief_path(bee_dir, job_id, min_round);
                                    let r_path = mailbox::result_path(bee_dir, job_id, min_round);
                                    let text = format!(
                                        "Round {min_round} brief: {}. Write your result to: {}",
                                        b_path.display(),
                                        r_path.display()
                                    );
                                    let send_args = paseo::send_argv(agent_id, &text);
                                    let _ = cli.call(&send_args);
                                } else if let Some(sent_at) = nudge_sent_at_ms
                                    && current_time_ms.saturating_sub(sent_at) >= 3000 {
                                        silent_idle = true;
                                        silent_idle_occurred.set(true);
                                    }
                            }
                            can_rearm = true;
                            last_wait_returned_at_ms = Some(current_time_ms);
                        }
                        Some(PaseoState::Blocked) => {
                            is_blocked = true;
                            in_error_fallback = false;
                            liveness = Some(Liveness::Alive { pid: 0 });
                        }
                        Some(PaseoState::Dead) => {
                            is_blocked = false;
                            in_error_fallback = true;
                            liveness = Some(Liveness::Absent);
                        }
                        None => {
                            liveness = Some(Liveness::Unknown);
                        }
                    }
                }
            } else {
                if wait_active {
                    let wait_status = cancel_guard.0.poll();
                    if let Some(status) = wait_status {
                        wait_active = false;
                        last_wait_returned_at_ms = Some(current_time_ms);
                        match status {
                            paseo::WaitStatus::Timeout => {
                                seen_working = true;
                                heartbeat_fresh = true;
                                last_heartbeat_ms = current_time_ms;
                                liveness = Some(Liveness::Alive { pid: 0 });
                                can_rearm = true;
                            }
                            paseo::WaitStatus::Idle => {
                                liveness = Some(Liveness::Alive { pid: 0 });
                                if seen_working && !result_ready {
                                    if !nudge_sent {
                                        nudge_sent = true;
                                        nudge_sent_at_ms = Some(current_time_ms);
                                        let b_path = mailbox::brief_path(bee_dir, job_id, min_round);
                                        let r_path = mailbox::result_path(bee_dir, job_id, min_round);
                                        let text = format!(
                                            "Round {min_round} brief: {}. Write your result to: {}",
                                            b_path.display(),
                                            r_path.display()
                                        );
                                        let send_args = paseo::send_argv(agent_id, &text);
                                        let _ = cli.call(&send_args);
                                    } else if let Some(sent_at) = nudge_sent_at_ms
                                        && current_time_ms.saturating_sub(sent_at) >= 3000 {
                                            silent_idle = true;
                                            silent_idle_occurred.set(true);
                                        }
                                }
                                can_rearm = true;
                            }
                            paseo::WaitStatus::Permission => {
                                is_blocked = true;
                                can_rearm = false;
                                liveness = Some(Liveness::Alive { pid: 0 });
                                last_inspect_ms = Some(current_time_ms);
                            }
                            paseo::WaitStatus::Error => {
                                in_error_fallback = true;
                                can_rearm = false;
                                last_inspect_ms = Some(current_time_ms);
                            }
                        }
                    } else if wait_deadline_ms.is_some_and(|deadline| current_time_ms >= deadline) {
                        cancel_guard.0.cancel();
                        wait_active = false;
                        in_error_fallback = true;
                        last_inspect_ms = None;
                    }
                }

                if !wait_active
                    && !is_blocked
                    && !in_error_fallback
                    && can_rearm
                    && !silent_idle
                    && last_wait_returned_at_ms.is_none_or(|t| current_time_ms.saturating_sub(t) >= 3000)
                {
                    let elapsed_idle = (current_time_ms.saturating_sub(last_heartbeat_ms) / 1000) as u64;
                    let remaining_idle = idle_timeout_secs.saturating_sub(elapsed_idle);
                    let wait_timeout = 60.min(remaining_idle.max(1));
                    cancel_guard.0.cancel();
                    cancel_guard.0.arm(wait_timeout);
                    wait_active = true;
                    wait_deadline_ms = Some(
                        current_time_ms + (wait_timeout as i64 + WAIT_DEADLINE_GRACE_SECS as i64) * 1000,
                    );
                    can_rearm = false;
                }
            }

            let mark = mailbox::read_mark(bee_dir, job_id).map(|(m, _)| m);
            PollTick {
                result_ready,
                heartbeat_fresh,
                pane_text: None,
                liveness,
                blocked: false,
                mark,
                silent_idle,
            }
        },
        sleep,
        now_for_loop,
    );

    if model_refused {
        return PollDecision::ModelMismatch;
    }
    if !model_recorded
        && let Some(ref info) = last_inspect_full {
            record_observed_model(bee_dir, job_id, agent_id, info, spec);
        }

    decision
}

fn parse_brief_filename(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("brief-")?.strip_suffix(".txt")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// `--continue <job-id>` (D3): reuse the EXISTING job mailbox — read the
/// highest prior round, render round N+1's brief, `agent prompt` it to the
/// job's recorded pane, then wait for round N+1's result under the same
/// timing and pane-lifecycle rules a fresh spawn uses. Never calls
/// `agent_start` — the whole point is addressing the SAME agent again, not
/// starting a second one.
///
/// When the job carries a `paused_limit_at` stamp, `--continue` takes the
/// same-round resume branch (herding-limit-pause D3) instead of advancing
/// to round N+1.
fn execute_continue(opts: &Options, herdr: &dyn PaneTransport) -> ExecResult {
    let bee_dir = opts.main_root.join(".bee");
    let job_id = &opts.job_id;
    let mailbox_path = mailbox::mailbox_dir(&bee_dir, job_id);
    let job_file_path = mailbox::job_path(&bee_dir, job_id);

    let refused = |refusal: ContinueRefusal| ExecResult {
        outcome: RunOutcome::ContinueRefused(refusal),
        pane_id: None,
        closed_pane: false,
    };

    // Job dir missing: no directory listing, or no readable job.json in it.
    let entries: Vec<String> = match std::fs::read_dir(&mailbox_path) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect(),
        Err(_) => return refused(ContinueRefusal::JobDirMissing { job_id: job_id.clone() }),
    };
    let mut job_value: Value = match std::fs::read_to_string(&job_file_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
    {
        Some(v) => v,
        None => return refused(ContinueRefusal::JobDirMissing { job_id: job_id.clone() }),
    };

    // herding-limit-pause D3: check for a limit pause stamp before the next-round logic.
    let paused_limit_at = job_value
        .get("paused_limit_at")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());

    if paused_limit_at.is_some() {
        let recorded_pane = job_value.get("pane_id").and_then(Value::as_str).map(str::to_string);
        let resume_round = entries
            .iter()
            .filter_map(|name| parse_brief_filename(name))
            .max()
            .or_else(|| job_value.get("round").and_then(Value::as_u64).map(|r| r as u32))
            .unwrap_or(1);
        let round_result = mailbox::result_path(&bee_dir, job_id, resume_round);
        let pointer = format!(
            "your session was paused by a usage limit; continue the task and write the round-{resume_round} result file at {}",
            round_result.display()
        );

        if opts.dry_run {
            return ExecResult {
                outcome: RunOutcome::DryRun(pointer),
                pane_id: None,
                closed_pane: false,
            };
        }

        // 1a. If the recorded pane is NOT alive: return PaneGone typed refusal
        let pane_id = match &recorded_pane {
            Some(p) if herdr.pane_alive(p) => p.clone(),
            _ => {
                return refused(ContinueRefusal::PaneGone {
                    job_id: job_id.clone(),
                    pane_id: recorded_pane,
                });
            }
        };

        // 1b. Deliver resume nudge through standard deliver_pointer path
        let round_ack = mailbox::ack_path(&bee_dir, job_id, resume_round);
        if let Err(e) = deliver_pointer(
            &pointer,
            &mut |p| herdr.agent_prompt(job_id, p, "working", AGENT_PROMPT_TIMEOUT_MS),
            &mut || status_with_activity(&bee_dir, job_id, resume_round, now_ms(), &mut || herdr.agent_status(job_id)),
            &mut || activity_says_working(&bee_dir, job_id, resume_round, now_ms()),
            &mut || round_ack.exists(),
            &mut || round_result.exists(),
            &mut |d| std::thread::sleep(d),
            &mut || now_ms(),
        ) {
            let msg = match &e {
                DeliveryError::Blocked => blocked_message(job_id, &pane_id, &pane_tail(herdr, &pane_id)),
                DeliveryError::NeverAcked { .. } | DeliveryError::NeverDelivered { .. } => {
                    diagnose_giveup(herdr, job_id, &pane_id, format!("agent prompt failed: {e}"))
                }
                _ => format!("agent prompt failed: {e}"),
            };
            return ExecResult { outcome: RunOutcome::SpawnFailed(msg), pane_id: Some(pane_id), closed_pane: false };
        }

        // On delivered: rewrite job.json WITHOUT paused_limit_at/limit_reset_hint (atomic)
        let mut updated_job = job_value.clone();
        if let Value::Object(ref mut m) = updated_job {
            m.remove("paused_limit_at");
            m.remove("limit_reset_hint");
        }
        if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &updated_job) {
            eprintln!("bee herding run --continue: could not update {}: {e}", job_file_path.display());
        }

        // Re-enter wait_for_round for the SAME round
        let started_at_ms = now_ms();
        let decision = wait_for_round(
            &bee_dir,
            job_id,
            &pane_id,
            resume_round,
            started_at_ms,
            opts.idle_timeout_secs,
            opts.ceiling_secs,
            herdr,
        );
        write_job_usage(&bee_dir, job_id, pane_usage(&bee_dir, job_id, job_value.get("kind").and_then(Value::as_str).unwrap_or("unknown")));

        let outcome = match decision {
            PollDecision::ResultReady => read_result(&bee_dir, job_id),
            PollDecision::TimedOutIdle => {
                let generic = idle_timeout_message(opts.idle_timeout_secs);
                RunOutcome::TimedOutIdle(diagnose_giveup(herdr, job_id, &pane_id, generic))
            }
            PollDecision::TimedOutCeiling => RunOutcome::TimedOutCeiling,
            PollDecision::PausedLimit => {
                stamp_paused_limit(&bee_dir, job_id, herdr, &pane_id);
                RunOutcome::PausedLimit
            }
            PollDecision::Died { pid } => RunOutcome::Died { pid },
            PollDecision::Blocked => {
                let tail = pane_tail(herdr, &pane_id);
                RunOutcome::PaneBlocked(blocked_message(job_id, &pane_id, &tail))
            }
            PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
            PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
            PollDecision::Marked(mailbox::Mark::CancelPending) => unreachable!("cancel_pending never ends wait_for_round"),
            PollDecision::ModelMismatch => unreachable!("only the paseo loop refuses a model mismatch"),
            PollDecision::Continue => unreachable!("run_poll_loop only returns on a non-Continue decision"),
        };

        let valid_result = matches!(outcome, RunOutcome::Result(_));
        let close = !matches!(outcome, RunOutcome::PausedLimit | RunOutcome::Interrupted | RunOutcome::Cancelled)
            && should_close_pane(valid_result, opts.close_always);
        let closed_pane = if matches!(outcome, RunOutcome::Cancelled) {
            true
        } else if close {
            match herdr.pane_close(&pane_id) {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("bee herding run --continue: could not close pane {pane_id}: {e}");
                    false
                }
            }
        } else {
            false
        };

        return ExecResult {
            outcome,
            pane_id: Some(pane_id),
            closed_pane,
        };
    }

    // herding-cockpit-completeness D1, D4: check mark on job
    if let Some((mark, _)) = mailbox::read_mark(&bee_dir, job_id) {
        match mark {
            mailbox::Mark::Cancelled | mailbox::Mark::CancelPending => {
                return refused(ContinueRefusal::Cancelled {
                    job_id: job_id.clone(),
                    mark,
                });
            }
            mailbox::Mark::Interrupted => {
                if let Err(e) = mailbox::clear_mark(&bee_dir, job_id) {
                    eprintln!("bee herding run --continue: could not clear mark for {job_id}: {e}");
                }
                if let Value::Object(ref mut m) = job_value {
                    m.remove("mark");
                    m.remove("mark_reason");
                    m.remove("mark_at");
                }
            }
        }
    }

    // No prior result: nothing to continue FROM.
    let prior_round = match mailbox::latest_result_round(&entries) {
        Some(r) => r,
        None => return refused(ContinueRefusal::NoPriorResult { job_id: job_id.clone() }),
    };
    let next_round = prior_round + 1;

    let recorded_pane = job_value.get("pane_id").and_then(Value::as_str).map(str::to_string);
    let worktree_root = job_value
        .get("cwd")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .unwrap_or_else(|| opts.cwd.clone());

    let recorded_expertise: Vec<ExpertiseEntry> = match job_value.get("expertise") {
        Some(val) => serde_json::from_value(val.clone()).unwrap_or_default(),
        None => Vec::new(),
    };
    let expertise = if opts.has_explicit_expertise {
        opts.expertise.clone()
    } else {
        recorded_expertise
    };

    let files: Vec<String> = Vec::new();
    let spec = BriefSpec {
        job_id,
        task: &opts.task,
        worktree_root: &worktree_root,
        files: &files,
        bee_dir: &bee_dir,
        round: next_round,
        expertise: &expertise,
        nickname: &opts.nickname,
        cell_id: opts.cell_id.as_deref(),
        allow_question: opts.allow_question,
        read_only: opts.read_only,
        time_limits: mailbox::TimeLimits { ceiling_secs: opts.ceiling_secs, idle_timeout_secs: opts.idle_timeout_secs },
    };
    let brief = mailbox::render_brief(&spec);

    if opts.dry_run {
        // Renders the round N+1 brief and sends nothing — no `PaneTransport` call
        // of any kind, the same contract a fresh spawn's `--dry-run` keeps.
        return ExecResult { outcome: RunOutcome::DryRun(brief), pane_id: None, closed_pane: false };
    }

    // Pane gone: no recorded pane, or `herdr pane list` no longer shows it.
    let pane_id = match &recorded_pane {
        Some(p) if herdr.pane_alive(p) => p.clone(),
        _ => {
            return refused(ContinueRefusal::PaneGone { job_id: job_id.clone(), pane_id: recorded_pane });
        }
    };

    let brief_file = mailbox::brief_path(&bee_dir, job_id, next_round);
    if let Err(e) = crate::fsutil::write_text_atomic(&brief_file, &brief) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", brief_file.display())),
            pane_id: Some(pane_id),
            closed_pane: false,
        };
    }
    let digest_file = mailbox::digest_path(&bee_dir, job_id, next_round);
    let digest = mailbox::dispatch_digest(&opts.task, &files);
    if let Err(e) = crate::fsutil::write_text_atomic(&digest_file, &digest) {
        return ExecResult {
            outcome: RunOutcome::SpawnFailed(format!("could not write {}: {e}", digest_file.display())),
            pane_id: Some(pane_id),
            closed_pane: false,
        };
    }
    let pointer = mailbox::pointer_prompt(&brief_file);
    let round_result = mailbox::result_path(&bee_dir, job_id, next_round);
    let round_ack = mailbox::ack_path(&bee_dir, job_id, next_round);
    if let Err(e) = deliver_pointer(
        &pointer,
        &mut |p| herdr.agent_prompt(job_id, p, "working", AGENT_PROMPT_TIMEOUT_MS),
        &mut || status_with_activity(&bee_dir, job_id, next_round, now_ms(), &mut || herdr.agent_status(job_id)),
        &mut || activity_says_working(&bee_dir, job_id, next_round, now_ms()),
        &mut || round_ack.exists(),
        &mut || round_result.exists(),
        &mut |d| std::thread::sleep(d),
        &mut || now_ms(),
    ) {
        let msg = match &e {
            DeliveryError::Blocked => blocked_message(job_id, &pane_id, &pane_tail(herdr, &pane_id)),
            DeliveryError::NeverAcked { .. } | DeliveryError::NeverDelivered { .. } => {
                diagnose_giveup(herdr, job_id, &pane_id, format!("agent prompt failed: {e}"))
            }
            _ => format!("agent prompt failed: {e}"),
        };
        return ExecResult { outcome: RunOutcome::SpawnFailed(msg), pane_id: Some(pane_id), closed_pane: false };
    }

    let kind = job_value.get("kind").and_then(Value::as_str).unwrap_or("unknown").to_string();
    let started_at = record_dispatch(&opts.main_root, opts, &kind, &pane_id);

    // Advance job.json's round so a THIRD `--continue` finds this round as
    // its prior one — everything else in job.json (pane_id, kind, cwd…)
    // stays as spawn recorded it.
    let mut updated_job = job_value.clone();
    if let Value::Object(ref mut m) = updated_job {
        m.insert("round".into(), Value::from(next_round));
        m.insert("continued_at".into(), Value::String(chrono::Utc::now().to_rfc3339()));
        if opts.has_explicit_expertise {
            m.insert("expertise".into(), serde_json::to_value(&opts.expertise).unwrap_or_default());
        }
    }
    if let Err(e) = crate::fsutil::write_json_atomic(&job_file_path, &updated_job) {
        eprintln!("bee herding run --continue: could not update {}: {e}", job_file_path.display());
    }

    let started_at_ms = now_ms();
    let decision = wait_for_round(
        &bee_dir,
        job_id,
        &pane_id,
        next_round,
        started_at_ms,
        opts.idle_timeout_secs,
        opts.ceiling_secs,
        herdr,
    );
    write_job_usage(&bee_dir, job_id, pane_usage(&bee_dir, job_id, &kind));

    let outcome = match decision {
        PollDecision::ResultReady => read_result(&bee_dir, job_id),
        PollDecision::TimedOutIdle => {
            let generic = idle_timeout_message(opts.idle_timeout_secs);
            RunOutcome::TimedOutIdle(diagnose_giveup(herdr, job_id, &pane_id, generic))
        }
        PollDecision::TimedOutCeiling => RunOutcome::TimedOutCeiling,
        PollDecision::PausedLimit => {
            stamp_paused_limit(&bee_dir, job_id, herdr, &pane_id);
            RunOutcome::PausedLimit
        }
        PollDecision::Died { pid } => RunOutcome::Died { pid },
        PollDecision::Blocked => {
            let tail = pane_tail(herdr, &pane_id);
            RunOutcome::PaneBlocked(blocked_message(job_id, &pane_id, &tail))
        }
        PollDecision::Marked(mailbox::Mark::Interrupted) => RunOutcome::Interrupted,
        PollDecision::Marked(mailbox::Mark::Cancelled) => RunOutcome::Cancelled,
        PollDecision::Marked(mailbox::Mark::CancelPending) => unreachable!("cancel_pending never ends wait_for_round"),
        PollDecision::ModelMismatch => unreachable!("only the paseo loop refuses a model mismatch"),
        PollDecision::Continue => unreachable!("run_poll_loop only returns on a non-Continue decision"),
    };

    let valid_result = matches!(outcome, RunOutcome::Result(_));
    let close = !matches!(outcome, RunOutcome::PausedLimit | RunOutcome::Interrupted | RunOutcome::Cancelled)
        && should_close_pane(valid_result, opts.close_always);
    let closed_pane = if matches!(outcome, RunOutcome::Cancelled) {
        true
    } else if close {
        match herdr.pane_close(&pane_id) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("bee herding run --continue: could not close pane {pane_id}: {e}");
                false
            }
        }
    } else {
        false
    };

    let res = ExecResult { outcome, pane_id: Some(pane_id.clone()), closed_pane };
    record_outcome(&opts.main_root, opts, &pane_id, &started_at, &res);
    res
}

fn outcome_label(o: &RunOutcome) -> &'static str {
    match o {
        RunOutcome::DryRun(_) => "dry_run",
        RunOutcome::ContinueRefused(_) => "continue_refused",
        RunOutcome::SpawnFailed(_) => "spawn_failed",
        RunOutcome::Result(r) => match r.status {
            MailboxStatus::Done => "done",
            MailboxStatus::Blocked => "blocked",
            MailboxStatus::Question => "question",
        },
        RunOutcome::Malformed { .. } => "malformed_result",
        RunOutcome::TimedOutIdle(_) => "timed_out_idle",
        RunOutcome::TimedOutCeiling => "timed_out_ceiling",
        RunOutcome::PausedLimit => "paused_limit",
        RunOutcome::Died { .. } => "died",
        RunOutcome::PaneBlocked(_) => "pane_blocked",
        RunOutcome::Interrupted => "interrupted",
        RunOutcome::Cancelled => "cancelled",
        RunOutcome::ModelMismatch(_) => "model_mismatch",
    }
}

fn exit_code_for(o: &RunOutcome) -> ExitCode {
    match o {
        RunOutcome::DryRun(_) => ExitCode::SUCCESS,
        RunOutcome::Result(r) if r.status == MailboxStatus::Done => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

/// `<main_root>/.bee/config.json`, parsed — `Value::Null` when the file is
/// absent or unparseable. This is the fail-open read `execute_new` has always
/// done for the agent registry; `run`'s transport selection reads the SAME
/// file for `herding.tmux.*`, so the two share one helper instead of two
/// drifting copies.
pub(crate) fn read_main_config(main_root: &Path) -> Value {
    let merged = crate::state::read_config_raw(main_root);
    if merged.is_empty() {
        Value::Null
    } else {
        Value::Object(merged)
    }
}

/// tmux-herding-transport D1: the already-decided transport kind, built into
/// the one object `execute` runs against. Pure over `(kind, cfg)` — no config
/// read, no environment sniff, no process — so a test names a kind and reads
/// the answer back through `name()`.
fn select_transport(kind: TransportKind, cfg: &Value) -> Box<dyn PaneTransport> {
    match kind {
        TransportKind::Herdr => Box::new(RealHerdr),
        TransportKind::Tmux => Box::new(RealTmux::new(TmuxSettings::from_config(cfg))),
    }
}

/// `run`'s whole transport decision: read `herding.transport` out of the main
/// checkout's config, then build it. An illegal value comes back `Err` with
/// the message `transport_kind` wrote (it names both legal spellings), and
/// `run` refuses on it BEFORE the job file, the mailbox, or any pane split —
/// a typo'd transport must never half-start a worker.
fn transport_for_run(main_root: &Path) -> Result<Box<dyn PaneTransport>, String> {
    let kind = crate::herding::transport_kind_at(main_root)?;
    Ok(select_transport(kind, &read_main_config(main_root)))
}

/// slp-followup-gaps D5: what happened when a carried dissent was written.
/// `recorded` is the only success signal; `error` names the reason on every
/// failure, and a failure NEVER swallows the dissent — the raw object still
/// rides the envelope beside this.
#[derive(Debug, Clone, PartialEq, Eq)]
struct DissentTranscript {
    recorded: bool,
    error: Option<String>,
}

/// Write one carried dissent through `record_dissent` — the SAME function
/// `bee cells dissent` routes to (verbs/cells/dissent.rs), never a second
/// copy of its rules. Two things are deliberately NOT done here:
///
/// * the severity is not checked — the closed set is `record_dissent`'s own
///   single check (D4), and its refusal message names the set;
/// * ownership is not forced — `--force-ownership` is an AUDITED override,
///   so a cell another session holds refuses and the refusal is REPORTED,
///   which is exactly D5's loud failure.
///
/// No `--cell-id` means there is no cell to record against: that is a
/// failure with a named reason, never a silent drop.
fn transcribe_dissent(root: &Path, cell_id: Option<&str>, dissent: &MailboxDissent) -> DissentTranscript {
    let Some(cell_id) = cell_id else {
        return DissentTranscript {
            recorded: false,
            error: Some(
                "this run carries no --cell-id, so there is no cell to record the dissent against — record it by hand with `bee cells dissent` against the cell this job was dispatched for".to_string(),
            ),
        };
    };
    match crate::verbs::cells::record_dissent_with_evidence(
        root,
        cell_id,
        &dissent.claim,
        &dissent.alternative,
        &dissent.severity,
        dissent.new_evidence.as_deref(),
        None,
        false,
    ) {
        Ok(_) => DissentTranscript { recorded: true, error: None },
        Err(crate::verbs::cells::Fail::Thrown(msg)) => {
            DissentTranscript { recorded: false, error: Some(msg) }
        }
        Err(crate::verbs::cells::Fail::Delegate) => DissentTranscript {
            recorded: false,
            error: Some(format!(
                "the dissent writer declined to record against cell \"{cell_id}\""
            )),
        },
    }
}

/// The exact JSON object `emit_result` prints under `--json`, built as a
/// value so the orchestrator's envelope can be asserted without capturing
/// stdout. Pure over `(opts, result, transport, dissent)`; `emit_result` only
/// prints what this returns — the dissent WRITE already happened in `run`,
/// and its outcome arrives here as data so this stays a pure builder.
///
/// Envelope keys:
/// - `job_id`: the job id string
/// - `seat`: string (D3: present only when --seat was passed)
/// - `outcome`: outcome label string (e.g. `done`, `blocked`, `spawn_failed`, `interrupted`, `cancelled`, ...)
/// - `pane_id`: string or null
/// - `closed_pane`: boolean
/// - `dry_run`: boolean
/// - `retryable`: boolean (present on every envelope except `done` and `dry_run`; true only for `spawn_failed`, false otherwise)
/// - `git`: object {branch, head_sha, base_sha, ahead, dirty, changed_paths} (D6: present only on done or blocked and only when cwd is a git checkout)
///
/// Note there is NO `status` key here and never was — done/blocked rides
/// `outcome`, built by `outcome_label`.
fn git_block(cwd: &Path, main_root: &Path) -> Option<Value> {
    use crate::verbs::worktree::run_git;

    let inside = run_git(cwd, &["rev-parse", "--is-inside-work-tree"]);
    if inside.status != Some(0) || inside.stdout.as_deref().unwrap_or("").trim() != "true" {
        return None;
    }

    let branch_out = run_git(cwd, &["rev-parse", "--abbrev-ref", "HEAD"]);
    if branch_out.status != Some(0) {
        return None;
    }
    let branch = branch_out.stdout.as_deref().unwrap_or("").trim().to_string();
    if branch.is_empty() {
        return None;
    }

    let head_out = run_git(cwd, &["rev-parse", "HEAD"]);
    if head_out.status != Some(0) {
        return None;
    }
    let head_sha = head_out.stdout.as_deref().unwrap_or("").trim().to_string();
    if head_sha.is_empty() {
        return None;
    }

    let main_head_out = run_git(main_root, &["rev-parse", "HEAD"]);
    if main_head_out.status != Some(0) {
        return None;
    }
    let main_sha = main_head_out.stdout.as_deref().unwrap_or("").trim();
    if main_sha.is_empty() {
        return None;
    }

    let merge_base_out = run_git(cwd, &["merge-base", "HEAD", main_sha]);
    if merge_base_out.status != Some(0) {
        return None;
    }
    let base_sha = merge_base_out.stdout.as_deref().unwrap_or("").trim().to_string();
    if base_sha.is_empty() {
        return None;
    }

    let range = format!("{base_sha}..HEAD");
    let ahead_out = run_git(cwd, &["rev-list", "--count", &range]);
    if ahead_out.status != Some(0) {
        return None;
    }
    let ahead: u64 = ahead_out.stdout.as_deref().unwrap_or("").trim().parse().ok()?;

    let porcelain_out = run_git(cwd, &["status", "--porcelain"]);
    if porcelain_out.status != Some(0) {
        return None;
    }
    let mut porcelain_paths = Vec::new();
    if let Some(stdout) = &porcelain_out.stdout {
        for line in stdout.lines() {
            let line = line.trim_end_matches(['\r', '\n']);
            if line.len() >= 4 {
                let rest = &line[3..];
                let path = match rest.split_once(" -> ") {
                    Some((_, dest)) => dest.trim(),
                    None => rest.trim(),
                };
                if !path.is_empty() {
                    porcelain_paths.push(path.to_string());
                }
            }
        }
    }
    let dirty = !porcelain_paths.is_empty();

    let diff_out = run_git(cwd, &["diff", "--name-only", &range]);
    if diff_out.status != Some(0) {
        return None;
    }
    let mut diff_paths = Vec::new();
    if let Some(stdout) = &diff_out.stdout {
        for line in stdout.lines() {
            let path = line.trim();
            if !path.is_empty() {
                diff_paths.push(path.to_string());
            }
        }
    }

    let mut changed_set = std::collections::BTreeSet::new();
    for p in diff_paths {
        changed_set.insert(p);
    }
    for p in porcelain_paths {
        changed_set.insert(p);
    }
    let changed_paths: Vec<Value> = changed_set.into_iter().map(Value::String).collect();

    Some(serde_json::json!({
        "branch": branch,
        "head_sha": head_sha,
        "base_sha": base_sha,
        "ahead": ahead,
        "dirty": dirty,
        "changed_paths": changed_paths,
    }))
}

fn result_envelope(
    opts: &Options,
    result: &ExecResult,
    transport: &str,
    dissent: Option<&DissentTranscript>,
) -> Value {
    let mut m = Map::new();
    m.insert("job_id".into(), Value::String(opts.job_id.clone()));
    if let Some(seat) = &opts.seat {
        m.insert("seat".into(), Value::String(seat.clone()));
    }
    m.insert("outcome".into(), Value::String(outcome_label(&result.outcome).to_string()));
    m.insert("pane_id".into(), result.pane_id.clone().map(Value::String).unwrap_or(Value::Null));
    m.insert("closed_pane".into(), Value::Bool(result.closed_pane));
    m.insert("dry_run".into(), Value::Bool(opts.dry_run));
    if let crate::fsutil::ReadJson::Parsed(Value::Object(job)) =
        crate::fsutil::read_json(&mailbox::job_path(&opts.main_root.join(".bee"), &opts.job_id))
    {
        for key in ["session_id", "steer_to"] {
            if let Some(v) = job.get(key).and_then(Value::as_str) {
                m.insert(key.into(), Value::String(v.to_string()));
            }
        }
    }
    let outcome = outcome_label(&result.outcome);
    if outcome != "done" && outcome != "dry_run" && !opts.dry_run {
        let retryable = matches!(result.outcome, RunOutcome::SpawnFailed(_));
        m.insert("retryable".into(), Value::Bool(retryable));
    }
    match &result.outcome {
        RunOutcome::Result(r) => {
            m.insert("summary".into(), Value::String(r.summary.clone()));
            m.insert(
                "files_changed".into(),
                Value::Array(r.files_changed.iter().cloned().map(Value::String).collect()),
            );
            if !r.proof.is_empty() || r.status != MailboxStatus::Question {
                m.insert("proof".into(), Value::String(r.proof.clone()));
            }
            if let Some(git) = git_block(&opts.cwd, &opts.main_root) {
                m.insert("git".into(), git);
            }
            // pi-result-mailbox D1/D2: the report travels as a PATH — never
            // its body, at any size (a long line read back through a tool
            // truncates, and a truncated envelope is unparseable). Both keys
            // obey the envelope's no-new-key law: a result with no report and
            // nothing to say about one adds neither.
            if let Some(p) = &r.report_path {
                m.insert("report_path".into(), Value::String(p.clone()));
            }
            if let Some(note) = &r.report_note {
                m.insert("report_note".into(), Value::String(note.clone()));
            }
            // StopAndAsk (a2affcba): carried to the orchestrator ONLY when the
            // worker offered them, so a plain done-result envelope keeps the
            // exact keys it had before this pair existed.
            if !r.options.is_empty() {
                m.insert(
                    "options".into(),
                    Value::Array(r.options.iter().cloned().map(Value::String).collect()),
                );
            }
            if let Some(leaning) = &r.leaning {
                m.insert("leaning".into(), Value::String(leaning.clone()));
            }
            let h = &r.handback;
            if let Some(reaction) = &h.reaction {
                m.insert("reaction".into(), Value::String(reaction.clone()));
            }
            for (key, list) in [("skipped", &h.skipped), ("unknowns", &h.unknowns), ("found", &h.found)] {
                if !list.is_empty() {
                    m.insert(key.into(), Value::Array(list.iter().cloned().map(Value::String).collect()));
                }
            }
            if let Some(stopped) = &h.stopped {
                m.insert("stopped".into(), Value::String(stopped.clone()));
            } else if h.reaction.as_deref() == Some("partial") {
                m.insert("stopped_missing".into(), Value::Bool(true));
            }
            if let Some(q) = &r.question {
                let mut qm = Map::new();
                qm.insert("text".into(), Value::String(q.text.clone()));
                qm.insert("kind".into(), Value::String(q.kind.clone()));
                m.insert("question".into(), Value::Object(qm));
            }
            if r.status == MailboxStatus::Question {
                m.insert("broker_running".into(), Value::Bool(is_broker_running(&opts.main_root)));
                m.insert(
                    "next".into(),
                    Value::String(
                        "the broker owns the job and the final result arrives as a new job".to_string(),
                    ),
                );
            }
            // slp-followup-gaps D5: a carried dissent ALWAYS rides the
            // envelope — on the happy path so the orchestrator sees what was
            // recorded, and on a failure so a lost voice can still be
            // recorded by hand. A result carrying none adds no key at all.
            if let Some(d) = &r.dissent {
                let mut dm = Map::new();
                dm.insert("claim".into(), Value::String(d.claim.clone()));
                dm.insert("alternative".into(), Value::String(d.alternative.clone()));
                dm.insert("severity".into(), Value::String(d.severity.clone()));
                if let Some(evidence) = &d.new_evidence {
                    dm.insert("new_evidence".into(), Value::String(evidence.clone()));
                }
                m.insert("dissent".into(), Value::Object(dm));
                if let Some(t) = dissent {
                    m.insert("dissent_recorded".into(), Value::Bool(t.recorded));
                    if let Some(err) = &t.error {
                        m.insert("dissent_error".into(), Value::String(err.clone()));
                    }
                }
            }
        }
        RunOutcome::SpawnFailed(msg) => {
            m.insert("error".into(), Value::String(msg.clone()));
            m.insert(
                "remedy".into(),
                Value::String(spawn_failed_remedy(
                    opts.cell_id.as_deref(),
                    opts.agent.as_deref(),
                    result.pane_id.as_deref(),
                )),
            );
        }
        RunOutcome::PaneBlocked(msg) | RunOutcome::ModelMismatch(msg) => {
            m.insert("error".into(), Value::String(msg.clone()));
        }
        // pi-result-mailbox D1: the error and the report ride back together —
        // and, exactly like every additive key above, `report_path` appears
        // ONLY when there is a report. A malformed result with none keeps the
        // exact key set it had before this feature.
        RunOutcome::Malformed { error, report_path } => {
            m.insert("error".into(), Value::String(error.clone()));
            if let Some(p) = report_path {
                m.insert("report_path".into(), Value::String(p.clone()));
            }
        }
        RunOutcome::ContinueRefused(refusal) => {
            m.insert("error".into(), Value::String(refusal.to_string()));
        }
        RunOutcome::DryRun(brief) => {
            m.insert("brief".into(), Value::String(brief.clone()));
            // tmux-herding-transport D1: additive, dry-run only — which
            // multiplexer the real run would have reached for.
            m.insert("transport".into(), Value::String(transport.to_string()));
            m.insert(
                "job_path".into(),
                Value::String(
                    mailbox::job_path(&opts.main_root.join(".bee"), &opts.job_id).display().to_string(),
                ),
            );
        }
        RunOutcome::Died { pid } => {
            if let Some(p) = pid {
                m.insert("pid".into(), Value::from(*p));
            }
        }
        RunOutcome::TimedOutIdle(msg) => {
            m.insert("error".into(), Value::String(msg.clone()));
        }
        RunOutcome::TimedOutCeiling
        | RunOutcome::PausedLimit
        | RunOutcome::Interrupted
        | RunOutcome::Cancelled => {}
    }
    if let Some(mismatch) = recorded_model_mismatch(&opts.main_root.join(".bee"), &opts.job_id) {
        m.insert("model_mismatch".into(), mismatch);
    }
    Value::Object(m)
}

fn emit_result(opts: &Options, result: &ExecResult, transport: &str, dissent: Option<&DissentTranscript>) {
    if opts.json {
        println!("{}", result_envelope(opts, result, transport, dissent));
    } else {
        println!(
            "bee herding run {}: {}{}",
            opts.job_id,
            outcome_label(&result.outcome),
            if result.closed_pane { " (pane closed)" } else { "" }
        );
        if let RunOutcome::Result(r) = &result.outcome
            && r.status == MailboxStatus::Question {
                println!("next: the broker owns the job and the final result arrives as a new job");
            }
    }
}

/// Env marker a detached runner carries, so it runs the job instead of
/// detaching again (decision b2f1afca part a).
const DETACHED_RUNNER_ENV: &str = "BEE_HERDING_DETACHED_RUNNER";

/// A run with an inbox session detaches its runner into its own process
/// group: Pi SIGKILLs a bash command's whole group on timeout, which killed
/// the run before it could close the worker pane. Dry runs and the runner
/// itself never detach; non-unix targets keep the foreground run.
fn should_detach(has_inbox_session: bool, dry_run: bool, runner_marker: Option<&str>) -> bool {
    cfg!(unix) && has_inbox_session && !dry_run && runner_marker != Some("1")
}

/// The runner's `herding run` arguments: every original flag, then the
/// launcher's job id. When the task did not come inline through `--task`,
/// the runner reads the launcher's task text from its stdin pipe. The second
/// value says whether that pipe carries the task.
fn runner_args(flags: &[&str], job_id: &str, dispatch_pane: Option<&str>) -> (Vec<String>, bool) {
    let inline_task = flags
        .iter()
        .position(|f| *f == "--task")
        .and_then(|i| flags.get(i + 1))
        .is_some_and(|t| !t.is_empty());
    let mut args: Vec<String> = ["herding", "run"].iter().chain(flags).map(|s| s.to_string()).collect();
    args.extend(["--job-id".to_string(), job_id.to_string()]);
    if !inline_task {
        args.extend(["--task-file".to_string(), "-".to_string()]);
    }
    if let Some(pane) = dispatch_pane {
        args.extend(["--dispatch-pane".to_string(), pane.to_string()]);
    }
    (args, !inline_task)
}

fn detached_envelope(job_id: &str, inbox_session: &str) -> Value {
    serde_json::json!({ "job_id": job_id, "outcome": "detached", "inbox_session": inbox_session })
}

#[cfg(unix)]
fn spawn_detached_runner(flags: &[&str], opts: &Options) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|e| format!("could not resolve the bee executable: {e}"))?;
    let (args, pipe_task) = runner_args(flags, &opts.job_id, opts.dispatch_pane.as_deref());
    let mut child = Command::new(exe)
        .args(&args)
        .env(DETACHED_RUNNER_ENV, "1")
        .stdin(if pipe_task { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|e| format!("could not start the detached runner: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(opts.task.as_bytes())
            .map_err(|e| format!("could not hand the task to the detached runner: {e}"))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn spawn_detached_runner(_flags: &[&str], _opts: &Options) -> Result<(), String> {
    Err("detached runs need a unix target".to_string())
}

/// What the receipt pre-flight DECIDED. Carries everything the caller needs to
/// print, so acting on it reads nothing further from disk.
#[derive(Debug, PartialEq, Eq)]
enum PreflightAction {
    /// The stored result for `round` is this dispatch's answer (D1/D5).
    ReturnReceipt { round: u32 },
    /// Same job id and round, different work (D3).
    Refuse { round: u32, result_path: PathBuf, stored_digest: String, incoming_digest: String },
    /// Nothing stored, or nothing readable enough to be sure — dispatch normally.
    Proceed,
}

/// The receipt pre-flight's DECISION, pure over the filesystem: it reads, it
/// decides, and it spawns nothing.
///
/// WHY THIS IS A SEPARATE FUNCTION. The decision belongs in `fn run` (D7) —
/// above the transport choice and above the detached re-launch, because that is
/// the only place that covers every dispatch path AND prints where the caller
/// can see it. But `fn run` builds the REAL transport, so a test that calls it
/// to check a decision really splits a pane and really starts
/// `herding.agent_command`. That happened: three tests added with the pre-flight
/// itself spawned a live `claude-sonnet` per `cargo test` run, each pointed at a
/// brief inside a `tempdir` the test then dropped — the agent read nothing, sat
/// idle, and the pane never closed. Twelve leaked sessions in one day, with the
/// asserts green throughout because they only checked `ExitCode::FAILURE`.
/// Splitting DECIDING from ACTING is what lets a test assert the outcome without
/// a process, and restores the promise this file already makes above
/// `PaneTransport`: no process anywhere in this crate's test suite.
///
/// The round is resolved exactly as the callee resolves it: 1 for a fresh run,
/// `latest_result_round + 1` for a `--continue`. Round 0 is the sentinel for
/// "a continue with no prior result" — there is nothing to replay, so nothing
/// to compare.
fn preflight_receipt(bee_dir: &Path, opts: &Options) -> PreflightAction {
    let round = if opts.is_continue {
        let dir = mailbox::mailbox_dir(bee_dir, &opts.job_id);
        let entries: Vec<String> = match std::fs::read_dir(&dir) {
            Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect(),
            Err(_) => Vec::new(),
        };
        match mailbox::latest_result_round(&entries) {
            Some(r) => r + 1,
            None => 0,
        }
    } else {
        1
    };

    if round == 0 {
        return PreflightAction::Proceed;
    }

    let result_path = mailbox::result_path(bee_dir, &opts.job_id, round);
    if !result_path.exists() {
        // Outcome 1: no stored result — a fresh job, or a worker that died
        // after its brief and must stay re-runnable under its own id.
        return PreflightAction::Proceed;
    }

    let digest_path = mailbox::digest_path(bee_dir, &opts.job_id, round);
    let files: Vec<String> = Vec::new();
    let incoming_digest = mailbox::dispatch_digest(&opts.task, &files);

    if !digest_path.exists() {
        // Outcome 2: result present, digest file ABSENT -> RETURN THE RECEIPT.
        // Every mailbox written before this feature has none; refusing them
        // would refuse the whole backlog of history.
        return PreflightAction::ReturnReceipt { round };
    }

    match std::fs::read_to_string(&digest_path) {
        Ok(content) => {
            let stored_digest = content.trim();
            if stored_digest == incoming_digest {
                // Outcome 3: digest MATCHES -> RETURN THE RECEIPT (D1).
                PreflightAction::ReturnReceipt { round }
            } else {
                // Outcome 4: digest DIFFERS -> REFUSE (D3).
                PreflightAction::Refuse {
                    round,
                    result_path,
                    stored_digest: stored_digest.to_string(),
                    incoming_digest,
                }
            }
        }
        Err(e) => {
            // Outcome 5: digest present but UNREADABLE -> PROCEED, saying so.
            // An ENOSPC or a permission fault must never refuse every dispatch.
            eprintln!(
                "bee herding run: could not read digest file {}: {e} — proceeding anyway",
                digest_path.display()
            );
            PreflightAction::Proceed
        }
    }
}

/// What the post-flight cell cap check DECIDED.
/// Pure over the filesystem — reads, decides, spawns nothing (D1, D3, D4, D6).
#[derive(Debug, PartialEq, Eq)]
enum PostflightCapAction {
    Refuse { cell_id: String },
    Proceed,
}

/// The post-flight cap check's DECISION, pure over the filesystem: it reads,
/// it decides, and it spawns nothing.
///
/// Refuses a herding run whose worker claimed success (MailboxStatus::Done) but
/// left its cell claimed without capping it (no capped_at stamp) (D1).
///
/// The decision fires ONLY when:
/// - opts.cell_id is Some (D4)
/// - the worker claimed success: RunOutcome::Result(r) with r.status == MailboxStatus::Done (D3)
///
/// When it fires, read that cell's record from `.bee/cells/<cell_id>.json`:
/// - If the cell file is missing or unparseable, falls open (Proceed) (D6)
/// - If the cell parses and is NOT capped (status != "capped" or no trace.capped_at), Refuses (D1)
/// - If the cell is capped (status == "capped" and non-empty trace.capped_at), Proceed
fn postflight_cap_check(
    main_root: &Path,
    cell_id: Option<&str>,
    outcome: &RunOutcome,
) -> PostflightCapAction {
    let Some(cell_id) = cell_id else {
        return PostflightCapAction::Proceed;
    };
    match outcome {
        RunOutcome::Result(r) if r.status == MailboxStatus::Done => {}
        _ => return PostflightCapAction::Proceed,
    }

    let cell_path = main_root.join(".bee").join("cells").join(format!("{cell_id}.json"));
    let Ok(raw) = std::fs::read_to_string(&cell_path) else {
        return PostflightCapAction::Proceed;
    };
    let Ok(cell) = serde_json::from_str::<Value>(&raw) else {
        return PostflightCapAction::Proceed;
    };

    let is_capped = cell.get("status").and_then(Value::as_str) == Some("capped")
        && cell
            .get("trace")
            .and_then(|t| t.get("capped_at"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());

    if !is_capped {
        PostflightCapAction::Refuse {
            cell_id: cell_id.to_string(),
        }
    } else {
        PostflightCapAction::Proceed
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PostflightCapResult {
    Capped,
    Uncapped,
    Refused(String),
}

fn settle_command(cell_id: &str, job_id: &str, proof_res: &str, refusal: &str) -> String {
    let mut cmd = format!("bee cells finish --id {cell_id} --from-job {job_id} --proof-result {proof_res} --no-mistakes");
    if refusal.contains("--principle-used") {
        cmd.push_str(" --principle-used \"<slug> — <the decision it changed>\"");
    }
    if refusal.contains("--sync-ack") {
        cmd.push_str(" --sync-ack \"<reason>\"");
    }
    cmd
}

fn floor_evidence_label(floor: &str) -> &'static str {
    match floor {
        "green:red-first" => "red-first evidence",
        "green:live" => "live evidence",
        "green:unit" => "unit-test evidence",
        _ => "its evidence",
    }
}

fn cell_settle_floor(main_root: &Path, cell_id: &str, proof_res: &str) -> Option<&'static str> {
    let cell_path = main_root.join(".bee").join("cells").join(format!("{cell_id}.json"));
    let raw = std::fs::read_to_string(&cell_path).ok()?;
    let cell: Value = serde_json::from_str(&raw).ok()?;
    let feature = cell.get("feature").and_then(Value::as_str).unwrap_or("");
    let class = crate::verbs::plan_group::route_class(main_root, feature);
    let floor = crate::verbs::cells::cell_proof_floor(&cell, class.as_deref())?;
    let effective = if proof_res == "<green:unit>" { "green:unit" } else { proof_res };
    if crate::verbs::cells::proof_meets_floor(floor, effective) {
        None
    } else {
        Some(floor)
    }
}

fn settle_hint(main_root: &Path, cell_id: &str, job_id: &str, proof_res: &str, refusal: &str) -> String {
    match cell_settle_floor(main_root, cell_id, proof_res) {
        Some(floor) => {
            let cmd = settle_command(cell_id, job_id, floor, refusal);
            let evidence = floor_evidence_label(floor);
            format!("settle with `{cmd}`\npass {floor} only with {evidence}")
        }
        None => format!("settle with `{}`", settle_command(cell_id, job_id, proof_res, refusal)),
    }
}

fn outcome_proof_result(outcome: &RunOutcome) -> String {
    match outcome {
        RunOutcome::Result(r) => crate::verbs::cells::parse_tests_proof(&r.proof).map(|(_, res, _)| res),
        _ => None,
    }
    .unwrap_or_else(|| "<green:unit>".to_string())
}

fn try_cap_finished_cell(
    opts: &Options,
    cell_id: &str,
    outcome: &RunOutcome,
) -> PostflightCapResult {
    let RunOutcome::Result(r) = outcome else {
        return PostflightCapResult::Uncapped;
    };
    let Some((_cmd, proof_res, proof_reason)) = crate::verbs::cells::parse_tests_proof(&r.proof) else {
        return PostflightCapResult::Uncapped;
    };
    if !crate::verbs::cells::PROOF_RESULT_VALUES.contains(&proof_res.as_str()) {
        return PostflightCapResult::Uncapped;
    }

    let cell_path = opts.main_root.join(".bee").join("cells").join(format!("{cell_id}.json"));
    let feature = std::fs::read_to_string(&cell_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get("feature").and_then(Value::as_str).map(str::to_string));
    let history_root = crate::verbs::cells::commit_trailer_history_root(&opts.main_root, feature.as_deref());
    let has_commit = crate::verbs::cells::commit_trailer_present(&history_root, cell_id)
        || crate::verbs::cells::commit_trailer_present(&opts.cwd, cell_id);
    if !has_commit {
        return PostflightCapResult::Uncapped;
    }

    let roots = crate::roots::resolve_store_root_worktree(&opts.cwd);
    let topo = match &roots {
        crate::roots::RootsWt::Go(r) => r.hold_topology(),
        _ => {
            let main_roots = crate::roots::resolve_store_root_worktree(&opts.main_root);
            match &main_roots {
                crate::roots::RootsWt::Go(r) => r.hold_topology(),
                _ => None,
            }
        }
    };
    let topo_ref = topo.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));

    let cap_flags = crate::verbs::cells::CapFlags {
        id: cell_id.to_string(),
        outcome: None,
        friction: None,
        files_changed: Vec::new(),
        deviations: Vec::new(),
        deviation: None,
        override_reason: String::new(),
        mistake: None,
        fix_at: None,
        no_mistakes: true,
        knowledge_used: None,
        knowledge_wrong: None,
        no_knowledge_used: false,
        principle_used: None,
        no_principle_used: false,
        session_flag: None,
        force_ownership: false,
        commit_pending: None,
        inline_reason: None,
        report: None,
        sync_ack: r.sync_ack.clone().filter(|s| !s.trim().is_empty()),
        from_job: Some(opts.job_id.clone()),
        proof_result: Some(proof_res.clone()),
        proof_reason: Some(proof_reason),
    };

    match crate::verbs::cells::finish_cap_and_release(&opts.main_root, topo_ref, cap_flags, None) {
        Ok(crate::verbs::reservations::Out::Emit(_, _, _)) => PostflightCapResult::Capped,
        Err(crate::verbs::cells::Fail::Thrown(refusal)) => PostflightCapResult::Refused(refusal),
        _ => PostflightCapResult::Uncapped,
    }
}

pub(super) fn run(flags: &[&str]) -> ExitCode {
    let mut opts = match parse_options(flags) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("bee herding run: {msg}");
            return ExitCode::FAILURE;
        }
    };

    // Idempotent Herding Receipts (ihr-2, D1, D3, D5, D6, D7):
    // Pre-flight runs in the parent before any transport choice or detached
    // re-launch. DECIDING is `preflight_receipt` (pure); ACTING is here, and
    // only here — see that function's note for why the split is load-bearing.
    let bee_dir = opts.main_root.join(".bee");
    match preflight_receipt(&bee_dir, &opts) {
        PreflightAction::Refuse { round, result_path, stored_digest, incoming_digest } => {
            eprintln!(
                "bee herding run: job \"{}\" round {} already has a stored receipt at {} with digest \"{}\" (incoming task digest is \"{}\") FIX: pass a fresh --job-id",
                opts.job_id,
                round,
                result_path.display(),
                stored_digest,
                incoming_digest,
            );
            return ExitCode::FAILURE;
        }
        PreflightAction::ReturnReceipt { round } => {
            write_inbox_marker(&bee_dir, &opts);
            let outcome = read_result_for_round(&bee_dir, &opts.job_id, round);
            let result = ExecResult { outcome, pane_id: None, closed_pane: false };
            if opts.json || opts.inbox_session.is_some() {
                println!("{}", result_envelope(&opts, &result, "replay", None));
            } else {
                emit_result(&opts, &result, "replay", None);
            }
            return ExitCode::SUCCESS;
        }
        PreflightAction::Proceed => {}
    }

    // tmux-herding-transport D1: the transport is chosen from config here,
    // before ANY side effect — an illegal `herding.transport` refuses with no
    // job file written and no pane split. When running in --no-pane mode (D11),
    // no pane multiplexer is needed.
    let main_cfg = read_main_config(&opts.main_root);
    if !opts.is_continue {
        if let Some(refusal) = super::wave::check_limits(&opts.main_root, &main_cfg) {
            if opts.json || opts.inbox_session.is_some() {
                println!("{refusal}");
            } else {
                eprintln!(
                    "bee herding run: refused {} FIX: {}",
                    refusal["reason"].as_str().unwrap_or(""),
                    refusal["fix"].as_str().unwrap_or("")
                );
            }
            return ExitCode::FAILURE;
        }
        export_depth(&mut opts.pane_env_passthrough, super::wave::herding_limits(&main_cfg), super::wave::herding_depth());
    }
    let paseo_spec = if !opts.no_pane {
        if let Some(agent_name) = opts.agent.as_deref() {
            match PaseoSpec::from_config(&main_cfg, agent_name) {
                Some(Ok(spec)) => Some(spec),
                Some(Err(e)) => {
                    eprintln!("bee herding run: {e}");
                    return ExitCode::FAILURE;
                }
                None => None,
            }
        } else {
            None
        }
    } else {
        None
    };
    let is_paseo_continue = if opts.is_continue && !opts.no_pane {
        let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
        std::fs::read_to_string(&job_file_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
            .and_then(|v| v.get("transport").and_then(Value::as_str).map(|s| s == "paseo"))
            .unwrap_or(false)
    } else {
        false
    };
    let (transport, transport_name) = if opts.no_pane {
        (None, "no-pane")
    } else if opts.claude_session.is_some() {
        (None, if paseo::inside_paseo() { "paseo" } else { "claude-session" })
    } else if paseo_spec.is_some() || is_paseo_continue {
        (None, "paseo")
    } else {
        match transport_for_run(&opts.main_root) {
            Ok(t) => {
                let name = t.name();
                (Some(t), name)
            }
            Err(msg) => {
                eprintln!("bee herding run: {msg}");
                return ExitCode::FAILURE;
            }
        }
    };
    if let Some(t) = &transport
        && !opts.is_continue
        && opts.dispatch_pane.is_none()
    {
        opts.dispatch_pane = t.pane_current().ok();
    }
    let marker = std::env::var(DETACHED_RUNNER_ENV).ok();
    if let (Some(session), true) =
        (opts.inbox_session.as_deref(), should_detach(opts.inbox_session.is_some(), opts.dry_run, marker.as_deref()))
    {
        return match spawn_detached_runner(flags, &opts) {
            Ok(()) => {
                println!("{}", detached_envelope(&opts.job_id, session));
                ExitCode::SUCCESS
            }
            Err(msg) => {
                eprintln!("bee herding run: {msg}");
                return ExitCode::FAILURE;
            }
        };
    }
    let result = if opts.no_pane {
        execute_no_pane(&opts)
    } else if let Some(ref session) = opts.claude_session {
        let claude = RealClaudeCli::new(cs::claude_command(&main_cfg));
        let cli = RealPaseoCli::new(paseo::paseo_command(&main_cfg)).with_timeout(Duration::from_secs(15));
        execute_session_model(&opts, session, &claude, &cli)
    } else if is_paseo_continue {
        let cmd = paseo::paseo_command(&main_cfg);
        let cli = RealPaseoCli::new(cmd).with_timeout(Duration::from_secs(15));
        execute_continue_paseo(&opts, &cli)
    } else if let Some(ref spec) = paseo_spec {
        let cmd = paseo::paseo_command(&main_cfg);
        let cli = RealPaseoCli::new(cmd).with_timeout(Duration::from_secs(15));
        let claude = RealClaudeCli::new(cs::claude_command(&main_cfg));
        execute_paseo_steered(&opts, spec, &cli, Some(&claude))
    } else {
        execute(&opts, transport.as_ref().unwrap().as_ref())
    };
    // slp-followup-gaps D4: a dissent the worker handed back as DATA is
    // transcribed here, through the one writer `bee cells dissent` calls, so
    // the record shape, the closed severity set, the secret scan, the blocker
    // tooth and the claim release all have exactly one implementation.
    let transcript = match &result.outcome {
        RunOutcome::Result(r) => r
            .dissent
            .as_ref()
            .map(|d| transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), d)),
        _ => None,
    };
    // D5: the exit code is unchanged by the transcription — a blocked result
    // already exits non-zero, and a failed write is reported, never voted on.
    //
    // herding-cap-check D1, D3, D4, D5, D6: post-flight cap check refuses a run
    // whose worker claimed success but left its cell uncapped.
    let cap_action = postflight_cap_check(&opts.main_root, opts.cell_id.as_deref(), &result.outcome);
    let exit = match cap_action {
        PostflightCapAction::Refuse { ref cell_id } => {
            match try_cap_finished_cell(&opts, cell_id, &result.outcome) {
                PostflightCapResult::Capped => {
                    eprintln!("bee herding run: capped cell \"{cell_id}\"");
                    ExitCode::SUCCESS
                }
                PostflightCapResult::Refused(refusal) => {
                    let proof_res = outcome_proof_result(&result.outcome);
                    eprintln!(
                        "bee herding run: worker reported success for cell \"{cell_id}\" without capping it — the cap refused: {refusal}\n{}",
                        settle_hint(&opts.main_root, cell_id, &opts.job_id, &proof_res, &refusal)
                    );
                    ExitCode::FAILURE
                }
                PostflightCapResult::Uncapped => {
                    let proof_res = outcome_proof_result(&result.outcome);
                    eprintln!(
                        "bee herding run: worker reported success for cell \"{cell_id}\" without capping it — {}",
                        settle_hint(&opts.main_root, cell_id, &opts.job_id, &proof_res, "")
                    );
                    ExitCode::FAILURE
                }
            }
        }
        PostflightCapAction::Proceed => exit_code_for(&result.outcome),
    };
    emit_result(&opts, &result, transport_name, transcript.as_ref());
    exit
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn depth_is_exported_only_when_a_depth_limit_is_set() {
        let mut env = BTreeMap::new();
        export_depth(&mut env, super::super::wave::HerdingLimits { concurrency: Some(4), depth: None }, 3);
        assert!(env.is_empty(), "no depth limit leaves the export byte-identical: {env:?}");
        export_depth(&mut env, super::super::wave::HerdingLimits { concurrency: None, depth: Some(2) }, 1);
        env.insert("BEE_HERDING_WORKER".to_string(), "1".to_string());
        assert_eq!(build_export_line(&env), "export BEE_HERDING_DEPTH='2' BEE_HERDING_WORKER='1'");
    }

    #[test]
    fn a_paseo_agent_declared_only_in_the_local_config_resolves() {
        let tmp = tempfile::tempdir().unwrap();
        let bee = tmp.path().join(".bee");
        std::fs::create_dir_all(&bee).unwrap();
        let agent = |model: &str| serde_json::json!({"paseo": {"provider": "claude", "model": model}});
        std::fs::write(
            bee.join("config.json"),
            serde_json::json!({"herding": {"agents": {"tracked-one": agent("claude-sonnet-5-5")}}}).to_string(),
        )
        .unwrap();
        std::fs::write(
            bee.join("config.local.json"),
            serde_json::json!({"herding": {"agents": {"local-one": agent("claude-haiku-5-5")}}}).to_string(),
        )
        .unwrap();
        let cfg = read_main_config(tmp.path());
        assert!(matches!(PaseoSpec::from_config(&cfg, "local-one"), Some(Ok(_))), "local agent unknown: {cfg}");
        assert!(matches!(PaseoSpec::from_config(&cfg, "tracked-one"), Some(Ok(_))), "tracked agent lost: {cfg}");
    }

    // ─── pure decisions ─────────────────────────────────────────────────

    #[cfg(unix)]
    #[test]
    fn detaches_only_with_an_inbox_session_outside_dry_run_and_the_runner() {
        assert!(should_detach(true, false, None));
        assert!(!should_detach(false, false, None));
        assert!(!should_detach(true, true, None));
        assert!(!should_detach(true, false, Some("1")));
    }

    #[test]
    fn runner_args_keep_every_flag_add_the_job_id_and_pipe_a_file_task() {
        let flags = ["--agent", "pi", "--task-file", "/tmp/t.md", "--inbox-session", "s1", "--json"];
        let (args, pipe) = runner_args(&flags, "job-9", None);
        let mut want: Vec<&str> = vec!["herding", "run"];
        want.extend(flags);
        want.extend(["--job-id", "job-9", "--task-file", "-"]);
        assert_eq!(args, want);
        assert!(pipe);
        // An inline --task already rides argv, so no pipe and no stdin read.
        let (args, pipe) = runner_args(&["--task", "do it", "--inbox-session", "s1"], "job-9", None);
        assert_eq!(args, ["herding", "run", "--task", "do it", "--inbox-session", "s1", "--job-id", "job-9"]);
        assert!(!pipe);
    }

    #[test]
    fn detached_envelope_carries_job_id_outcome_and_inbox_session() {
        let v = detached_envelope("job-9", "s1");
        assert_eq!(v["job_id"], "job-9");
        assert_eq!(v["outcome"], "detached");
        assert_eq!(v["inbox_session"], "s1");
    }

    #[test]
    fn split_direction_is_right_only_when_the_parent_is_the_callers_own_pane() {
        // D2: the caller's own pane is the MAIN pane. Splitting it is what
        // creates the worker column, and it happens exactly once.
        assert_eq!(split_direction(true), "right");
        // Every other parent is already inside the worker column, so the
        // column grows downward instead of eating into the main pane.
        assert_eq!(split_direction(false), "down");
    }

    // ─── D2: the worker column's width — floor, cap, and the ratio ───────

    #[test]
    fn first_split_gives_the_worker_a_third_of_a_wide_parent_not_half() {
        // The live tab the decision was measured on: 173 columns. A third
        // is 57, under the 60-column floor, so the floor wins — and the
        // main pane keeps 113, far the larger share.
        let (child, ratio) = first_split_geometry(173);
        assert_eq!(child, 60);
        assert!((ratio - (113.0 / 173.0)).abs() < 1e-12, "ratio is the parent's keep-share: {ratio}");

        // A genuinely wide tab, where a third clears the floor on its own:
        // 240 columns hands the worker 80 and keeps 160.
        let (child, ratio) = first_split_geometry(240);
        assert_eq!(child, 80, "a third of 240, not half");
        assert!((ratio - (160.0 / 240.0)).abs() < 1e-12, "{ratio}");
    }

    #[test]
    fn the_sixty_column_floor_wins_where_a_third_would_be_too_thin() {
        // 150 columns: a third is 50, below the minimum a worker needs to
        // accept a submission at all, so the child is floored up to 60 and
        // the main pane still keeps the larger 90.
        let (child, ratio) = first_split_geometry(150);
        assert_eq!(child, MIN_PANE_WIDTH);
        assert!((ratio - (90.0 / 150.0)).abs() < 1e-12, "{ratio}");
        assert!(narrow_pane_refusal("w1:p1", child).is_none(), "a floored 60-column child is workable");
    }

    #[test]
    fn the_half_cap_holds_where_a_third_and_a_half_converge() {
        // 120 columns: a third is 40, floored to 60 — which is also exactly
        // half. The cap keeps the child from ever exceeding half, so the
        // two converge and neither side is starved.
        let (child, ratio) = first_split_geometry(120);
        assert_eq!(child, 60);
        assert!((ratio - 0.5).abs() < 1e-12, "an even split is the narrowest D2 ever allows: {ratio}");
        assert!(narrow_pane_refusal("w1:p1", child).is_none());

        // Below that, the cap wins over the floor and the child lands under
        // the minimum — the refusal fires and the fresh-tab path takes over.
        let (child, _) = first_split_geometry(100);
        assert_eq!(child, 50, "half of 100, capped — never the 60 the floor asked for");
        assert!(narrow_pane_refusal("w1:p1", child).is_some(), "a 50-column child must refuse");
    }

    // ─── D2/hps-13: main-pane-excluding parent + child-side width guard ──

    #[test]
    fn resolve_split_parent_never_picks_the_callers_own_pane_once_another_exists() {
        // D2's core: the caller's own pane is the LARGEST here by area, and
        // the retired hps-12 rule would have split it again. It is excluded
        // outright, so the roomiest WORKER pane takes the split instead.
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 113, height: 50 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 60, height: 25 },
            PaneGeom { pane_id: "w1:p3".to_string(), x: 0, y: 0, width: 60, height: 12 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p2", "the main pane is never split twice");
        assert_eq!(parent.direction, "down");
        assert!((parent.ratio - 0.5).abs() < 1e-12, "a down split stays even: {}", parent.ratio);
        assert!(parent.refusal.is_none(), "a down split keeps the parent's 60 columns: {:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_stacks_a_band_instead_of_narrowing_a_populated_tab_again() {
        // Shaped like the live 60/30/15 measurement: the caller's own pane
        // is excluded, so the roomiest of the rest takes a "down" split,
        // which leaves its 60 columns untouched in the child.
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 30, height: 43 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 60, height: 43 },
            PaneGeom { pane_id: "w1:p3".to_string(), x: 0, y: 0, width: 15, height: 43 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p2");
        assert_eq!(parent.direction, "down");
        assert!(parent.refusal.is_none(), "a down split keeps the parent's 60 columns: {:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_splits_the_callers_own_pane_only_when_it_is_alone() {
        // The live D5 shape: a 120x43 tab root, the caller's own and the
        // only pane. This is the one split it ever takes — "right", and its
        // child lands at exactly the 60-column minimum, workable.
        let panes = vec![PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 120, height: 43 }];
        let parent = resolve_split_parent(Some(&panes), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p1");
        assert_eq!(parent.direction, "right");
        assert!((parent.ratio - 0.5).abs() < 1e-12, "{}", parent.ratio);
        assert!(parent.refusal.is_none(), "a 60-column right-split child is workable: {:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_carries_the_one_third_ratio_on_the_first_split_of_a_wide_tab() {
        // The uat tab: 173x50, one pane. The worker column is 60 wide and
        // the human keeps 113 — the whole point of D2.
        let panes = vec![PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 173, height: 50 }];
        let parent = resolve_split_parent(Some(&panes), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p1");
        assert_eq!(parent.direction, "right");
        assert!((parent.ratio - (113.0 / 173.0)).abs() < 1e-12, "the main pane keeps 113: {}", parent.ratio);
        assert!(parent.ratio > 0.5, "the main pane must keep MORE than half: {}", parent.ratio);
        assert!(parent.refusal.is_none(), "{:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_a_down_split_never_narrows_so_the_parents_own_width_is_the_guard() {
        // A tab that already holds a worker pane: the parent is that worker
        // and the direction is "down", which leaves width unchanged — the
        // child is exactly as wide as the parent, so a 60-wide worker is
        // workable with no narrowing penalty.
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 60, height: 90 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 60, height: 40 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p2");
        assert_eq!(parent.direction, "down");
        assert!(parent.refusal.is_none(), "a down split keeps width unchanged: {:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_falls_back_to_own_pane_when_the_layout_is_unreadable() {
        let parent = resolve_split_parent(None, "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p1");
        assert_eq!(parent.direction, "right");
        assert!((parent.ratio - 0.5).abs() < 1e-12, "a widthless fallback keeps the old even split");
        assert!(parent.refusal.is_none(), "an unreadable layout must never refuse: {:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_falls_back_to_own_pane_when_the_layout_names_no_candidate() {
        let parent = resolve_split_parent(Some(&[]), "w1:p1", false);
        assert_eq!(parent.pane_id, "w1:p1");
        assert_eq!(parent.direction, "right");
        assert!(parent.refusal.is_none());
    }

    #[test]
    fn resolve_split_parent_refuses_a_parent_below_the_minimum_width_naming_it() {
        // The caller's own pane, alone: a "right" split, and 15 columns cap
        // at a 7-column child — the width the refusal must name.
        let panes = vec![PaneGeom { pane_id: "w1:p3".to_string(), x: 0, y: 0, width: 15, height: 43 }];
        let parent = resolve_split_parent(Some(&panes), "w1:p3", false);
        assert_eq!(parent.pane_id, "w1:p3");
        let msg = parent.refusal.expect("a 7-column child is below the minimum and must refuse");
        assert!(msg.contains("w1:p3"), "{msg}");
        assert!(msg.contains("7"), "{msg}");
        assert!(msg.contains("60"), "{msg}");
    }

    // ─── psd-12: a worker caller stacks inside the worker column ─────────

    #[test]
    fn resolve_split_parent_a_worker_caller_splits_its_own_pane_down_never_the_main_pane() {
        // The live nested hat wave: the caller w1:p2 is a worker pane; the
        // human's main pane w1:p1 is the largest, and today's rule split it.
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 113, height: 50 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 60, height: 25 },
            PaneGeom { pane_id: "w1:p3".to_string(), x: 0, y: 0, width: 60, height: 25 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p2", true);
        assert_eq!(parent.pane_id, "w1:p2", "a worker caller stacks under itself");
        assert_eq!(parent.direction, "down");
        assert!((parent.ratio - DOWN_SPLIT_RATIO).abs() < 1e-12, "{}", parent.ratio);
        assert!(parent.refusal.is_none(), "{:?}", parent.refusal);
    }

    #[test]
    fn resolve_split_parent_a_non_worker_caller_keeps_the_roomiest_other_pane() {
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 113, height: 50 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 60, height: 25 },
            PaneGeom { pane_id: "w1:p3".to_string(), x: 0, y: 0, width: 60, height: 12 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p3", false);
        assert_eq!(parent.pane_id, "w1:p1", "a top-level choice is unchanged: roomiest other pane");
        assert_eq!(parent.direction, "down");
        assert!(parent.refusal.is_none());
    }

    #[test]
    fn resolve_split_parent_a_worker_caller_too_narrow_still_refuses_into_the_fresh_tab_path() {
        let panes = vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 150, height: 50 },
            PaneGeom { pane_id: "w1:p2".to_string(), x: 0, y: 0, width: 40, height: 50 },
        ];
        let parent = resolve_split_parent(Some(&panes), "w1:p2", true);
        assert_eq!(parent.pane_id, "w1:p2");
        assert_eq!(parent.direction, "down");
        let msg = parent.refusal.expect("a 40-column down child is below the minimum and must refuse");
        assert!(msg.contains("w1:p2") && msg.contains("40"), "{msg}");
    }

    #[test]
    fn narrow_pane_refusal_is_none_at_and_above_the_minimum() {
        assert!(narrow_pane_refusal("w1:p1", 60).is_none());
        assert!(narrow_pane_refusal("w1:p1", 120).is_none());
    }

    #[test]
    fn extract_pane_layout_reads_the_captured_live_reply() {
        // Captured from `herdr pane layout --pane w4:p4` against a clean
        // tab whose only pane was 120x43.
        let body = r#"{"result":{"layout":{"tab_id":"w4:t4","panes":[{"pane_id":"w4:p4","rect":{"height":43,"width":120,"x":36,"y":1}}],"splits":[]}}}"#;
        let v: Value = serde_json::from_str(body).unwrap();
        let panes = extract_pane_layout(&v).expect("captured reply parses");
        // The rect is read WHOLE — the origin the captured body carries
        // (x 36, y 1) is what the cockpit's "leftmost pane is chat" rule
        // reads, so it must survive the parse rather than flatten to zero.
        assert_eq!(panes, vec![PaneGeom {
            pane_id: "w4:p4".to_string(),
            x: 36,
            y: 1,
            width: 120,
            height: 43
        }]);
    }

    #[test]
    fn extract_pane_layout_defaults_a_missing_origin_instead_of_dropping_the_pane() {
        // A rect with no `x`/`y` still describes a splittable pane, and the
        // split-parent rule is pure over area — losing the row would cost a
        // spawn, so the origin falls back to 0 and the row survives.
        let body = r#"{"result":{"layout":{"panes":[
            {"pane_id":"w4:p4","rect":{"height":43,"width":120}}
        ]}}}"#;
        let v: Value = serde_json::from_str(body).unwrap();
        let panes = extract_pane_layout(&v).expect("a rect with no origin still parses");
        assert_eq!(panes.len(), 1);
        assert_eq!((panes[0].x, panes[0].y), (0, 0));
        assert_eq!(panes[0].width, 120);
    }

    #[test]
    fn extract_pane_layout_reads_multiple_sibling_panes() {
        let body = r#"{"result":{"layout":{"tab_id":"w4:t4","panes":[
            {"pane_id":"w4:p1","rect":{"height":43,"width":30,"x":0,"y":1}},
            {"pane_id":"w4:p2","rect":{"height":43,"width":60,"x":30,"y":1}}
        ],"splits":[]}}}"#;
        let v: Value = serde_json::from_str(body).unwrap();
        let panes = extract_pane_layout(&v).expect("captured reply parses");
        assert_eq!(panes.len(), 2);
        assert_eq!(panes[1].pane_id, "w4:p2");
        assert_eq!(panes[1].width, 60);
        // Two side-by-side panes are told apart by their origins alone —
        // the leftmost is the one the cockpit calls chat.
        assert_eq!((panes[0].x, panes[0].y), (0, 1));
        assert_eq!((panes[1].x, panes[1].y), (30, 1));
    }

    #[test]
    fn extract_pane_layout_is_none_on_the_old_shallow_path_without_the_layout_wrapper() {
        // Guards against regressing to the shape this cell fixed: `panes`
        // sitting straight under `result` (one level too shallow) must not
        // be picked up.
        let v: Value = serde_json::from_str(
            r#"{"result":{"panes":[{"pane_id":"w4:p4","rect":{"height":43,"width":120}}]}}"#,
        )
        .unwrap();
        assert_eq!(extract_pane_layout(&v), None);
    }

    #[test]
    fn extract_tab_create_root_pane_reads_the_captured_live_reply() {
        // Captured from `herdr tab create --workspace w4 --cwd <path>
        // --label bee-probe`, trimmed.
        let body = r#"{"id":"cli:tab:create","result":{"root_pane":{"pane_id":"w4:p31","cwd":"<path>","tab_id":"w4:tE","workspace_id":"w4"},"tab":{"tab_id":"w4:tE"}}}"#;
        let v: Value = serde_json::from_str(body).unwrap();
        assert_eq!(extract_tab_create_root_pane(&v), Some("w4:p31".to_string()));
    }

    #[test]
    fn extract_tab_create_root_pane_is_none_when_root_pane_is_missing() {
        let v: Value = serde_json::from_str(r#"{"result":{"tab":{"tab_id":"w4:tE"}}}"#).unwrap();
        assert_eq!(extract_tab_create_root_pane(&v), None);
    }

    #[test]
    fn tab_create_argv_carries_no_focus_last_and_nothing_else() {
        // The fresh-tab fallback must be as focus-safe as `pane_split`:
        // without `--no-focus`, herdr jumps the human to the worker's new
        // tab the moment a pane is too small to split.
        assert_eq!(
            tab_create_argv("w4", "/repo/wt", "bee-probe"),
            ["tab", "create", "--workspace", "w4", "--cwd", "/repo/wt", "--label", "bee-probe", "--no-focus"]
        );
    }

    #[test]
    fn herdr_pane_send_key_argv_shape() {
        assert_eq!(
            pane_send_key_argv("w1:p1", "esc"),
            ["pane", "send-keys", "w1:p1", "esc"]
        );
    }

    #[test]
    fn fake_herdr_records_pane_send_key_calls() {
        let fake = FakeHerdr::new();
        fake.pane_send_key("w1:p2", "esc").unwrap();
        assert_eq!(fake.send_key_calls(), vec![("w1:p2".to_string(), "esc".to_string())]);
    }

    #[test]
    fn pane_workspace_splits_at_the_first_colon() {
        assert_eq!(pane_workspace("w4:p31"), "w4");
        assert_eq!(pane_workspace("no-colon"), "no-colon");
    }

    #[test]
    fn should_close_pane_matches_the_d6_lifecycle_rule() {
        assert!(should_close_pane(true, false), "a valid result closes the pane");
        assert!(!should_close_pane(false, false), "a failure keeps the pane open");
        assert!(should_close_pane(false, true), "--close-always closes on a failure too");
        assert!(should_close_pane(true, true), "--close-always closes on a valid result too");
    }

    #[test]
    fn decide_poll_reports_result_ready_regardless_of_timers() {
        assert_eq!(decide_poll(0, 0, 0, 1, 1, true, None, None, false), PollDecision::ResultReady);
    }

    #[test]
    fn decide_poll_extends_on_a_fresh_heartbeat() {
        assert_eq!(decide_poll(5_000, 0, 5_000, 60, 3_600, false, None, None, false), PollDecision::Continue);
    }

    #[test]
    fn decide_poll_times_out_idle_when_the_heartbeat_goes_stale() {
        assert_eq!(decide_poll(61_000, 0, 0, 60, 3_600, false, None, None, false), PollDecision::TimedOutIdle);
    }

    #[test]
    fn decide_poll_ceiling_caps_even_with_a_fresh_heartbeat() {
        assert_eq!(decide_poll(3_600_000, 0, 3_599_000, 60, 3_600, false, None, None, false), PollDecision::TimedOutCeiling);
    }

    #[test]
    fn decide_poll_pauses_on_limit_when_heartbeat_stale_and_pane_matches_limit_pattern() {
        assert_eq!(
            decide_poll(61_000, 0, 0, 60, 3_600, false, Some("You've hit your session limit · resets 6:20pm"), None, false),
            PollDecision::PausedLimit
        );
        assert_eq!(
            decide_poll(61_000, 0, 0, 60, 3_600, false, Some("warning: usage limit reached"), None, false),
            PollDecision::PausedLimit
        );
    }

    #[test]
    fn decide_poll_keeps_waiting_with_fresh_heartbeat_even_if_pane_mentions_limit() {
        assert_eq!(
            decide_poll(5_000, 0, 5_000, 60, 3_600, false, Some("hit your session limit"), None, false),
            PollDecision::Continue
        );
    }

    #[test]
    fn decide_poll_times_out_idle_when_heartbeat_stale_and_pane_does_not_match_limit() {
        assert_eq!(
            decide_poll(61_000, 0, 0, 60, 3_600, false, Some("compilation error: mismatched types"), None, false),
            PollDecision::TimedOutIdle
        );
    }

    #[test]
    fn decide_poll_silent_idle_times_out_before_idle_timeout() {
        assert_eq!(
            decide_poll(5_000, 0, 5_000, 60, 3_600, false, None, None, true),
            PollDecision::TimedOutIdle
        );
        assert_eq!(
            decide_poll(0, 0, 0, 1, 1, true, None, None, true),
            PollDecision::ResultReady
        );
        assert_eq!(
            decide_poll(3_600_000, 0, 3_599_000, 60, 3_600, false, None, None, true),
            PollDecision::TimedOutCeiling
        );
    }

    #[test]
    fn run_poll_loop_returns_result_ready_as_soon_as_a_tick_reports_it() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                PollTick { result_ready: ticks >= 3, heartbeat_fresh: false, pane_text: None, liveness: None, blocked: false, mark: None, silent_idle: false }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(ticks, 3);
    }

    #[test]
    fn run_poll_loop_times_out_idle_when_the_heartbeat_never_refreshes() {
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            5,
            3_600,
            Duration::from_millis(0),
            |_| PollTick { result_ready: false, heartbeat_fresh: false, pane_text: None, liveness: None, blocked: false, mark: None, silent_idle: false },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::TimedOutIdle);
    }

    #[test]
    fn run_poll_loop_hits_the_ceiling_even_with_a_heartbeat_every_tick() {
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            3_600,
            5,
            Duration::from_millis(0),
            |_| PollTick { result_ready: false, heartbeat_fresh: true, pane_text: None, liveness: None, blocked: false, mark: None, silent_idle: false },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::TimedOutCeiling);
    }

    #[test]
    fn run_poll_loop_passes_stale_flag_false_on_fresh_ticks_and_true_when_stale() {
        let mut flags = Vec::new();
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            5,
            3_600,
            Duration::from_millis(0),
            |stale| {
                flags.push(stale);
                PollTick {
                    result_ready: flags.len() >= 7,
                    heartbeat_fresh: flags.len() <= 2,
                    pane_text: None,
                    liveness: None,
                    blocked: false,
                    mark: None,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(flags, vec![false, false, false, false, false, false, true]);
    }

    #[test]
    fn run_poll_loop_ends_at_once_on_a_blocked_tick_without_burning_the_idle_timeout() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            900,
            21_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                PollTick { result_ready: false, heartbeat_fresh: false, pane_text: None, liveness: None, blocked: true, mark: None, silent_idle: false }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Blocked);
        assert_eq!(ticks, 1, "blocked ends the wait on the very first tick");
    }

    #[test]
    fn run_poll_loop_lets_a_same_tick_result_win_over_blocked() {
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            900,
            21_600,
            Duration::from_millis(0),
            |_| PollTick { result_ready: true, heartbeat_fresh: false, pane_text: None, liveness: None, blocked: true, mark: None, silent_idle: false },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::ResultReady);
    }

    #[test]
    fn run_poll_loop_returns_interrupted_on_an_interrupted_tick() {
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| PollTick {
                result_ready: false,
                heartbeat_fresh: false,
                pane_text: None,
                liveness: None,
                blocked: false,
                mark: Some(mailbox::Mark::Interrupted),
                silent_idle: false,
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Marked(mailbox::Mark::Interrupted));
    }

    #[test]
    fn run_poll_loop_returns_cancelled_on_a_cancelled_tick() {
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| PollTick {
                result_ready: false,
                heartbeat_fresh: false,
                pane_text: None,
                liveness: None,
                blocked: false,
                mark: Some(mailbox::Mark::Cancelled),
                silent_idle: false,
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Marked(mailbox::Mark::Cancelled));
    }

    #[test]
    fn run_poll_loop_keeps_waiting_on_cancel_pending() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                let mark = if ticks == 1 {
                    Some(mailbox::Mark::CancelPending)
                } else {
                    Some(mailbox::Mark::Cancelled)
                };
                PollTick {
                    result_ready: false,
                    heartbeat_fresh: true,
                    pane_text: None,
                    liveness: None,
                    blocked: false,
                    mark,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Marked(mailbox::Mark::Cancelled));
        assert_eq!(ticks, 2, "cancel_pending must keep waiting until cancelled or outcome");
    }

    #[test]
    fn execute_interrupted_leaves_pane_open() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.close_always = true; // prove even close_always does not close interrupted pane (D1)
        seed_ack(tmp.path(), &opts.job_id, 1);
        let bee_dir = tmp.path().join(".bee");
        let job_id = opts.job_id.clone();
        let bee_dir_clone = bee_dir.clone();
        let writer = std::thread::spawn(move || {
            wait_for_pane_stamp(&bee_dir_clone, &job_id);
            mailbox::write_mark(&bee_dir_clone, &job_id, mailbox::Mark::Interrupted, "user").unwrap();
        });
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        writer.join().unwrap();
        assert!(matches!(result.outcome, RunOutcome::Interrupted), "got {:?}", result.outcome);
        assert!(!result.closed_pane, "interrupted must leave pane open (D1)");
        assert!(fake.closed.borrow().is_empty(), "herdr pane_close must not be called");
    }

    #[test]
    fn execute_cancelled_records_closed_pane_true() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_ack(tmp.path(), &opts.job_id, 1);
        let bee_dir = tmp.path().join(".bee");
        let job_id = opts.job_id.clone();
        let bee_dir_clone = bee_dir.clone();
        let writer = std::thread::spawn(move || {
            wait_for_pane_stamp(&bee_dir_clone, &job_id);
            mailbox::write_mark(&bee_dir_clone, &job_id, mailbox::Mark::Cancelled, "user").unwrap();
        });
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        writer.join().unwrap();
        assert!(matches!(result.outcome, RunOutcome::Cancelled), "got {:?}", result.outcome);
        assert!(result.closed_pane, "cancelled records closed_pane true (D4)");
    }

    // ─── hps-7: prompt diagnosis, pure (D5) ────────────────────────────

    #[test]
    fn find_prompt_diagnosis_finds_a_short_hint_line_that_survives_clipping_where_the_question_would_not() {
        // The live acceptance probe's exact shape: an eight-column-wide
        // capture clips the question itself down to unmatchable fragments,
        // but a short confirmation hint on its OWN line needs no clipping
        // margin at all and still lands whole.
        let clipped_pane = "Do you t\nrust wor\n(y/n)\n";
        assert!(
            !clipped_pane.to_lowercase().contains("do you trust this folder"),
            "the clipped capture must not contain the long needle — that is the whole premise"
        );
        assert_eq!(find_prompt_diagnosis(clipped_pane), Some("(y/n)".to_string()));
    }

    #[test]
    fn find_prompt_diagnosis_matches_the_navigation_arrows() {
        assert_eq!(find_prompt_diagnosis("choose one:\n↑/↓ to move, enter to select\n"), Some("↑/↓ to move, enter to select".to_string()));
    }

    #[test]
    fn find_prompt_diagnosis_matches_a_selection_caret() {
        assert_eq!(find_prompt_diagnosis("  yes\n❯ no\n"), Some("❯ no".to_string()));
    }

    #[test]
    fn find_prompt_diagnosis_matches_a_line_ending_in_a_question_mark() {
        assert_eq!(find_prompt_diagnosis("some banner\nContinue anyway?\n"), Some("Continue anyway?".to_string()));
    }

    #[test]
    fn find_prompt_diagnosis_is_case_insensitive_on_its_pattern_table() {
        assert_eq!(find_prompt_diagnosis("Overwrite the file [Y/n]\n"), Some("Overwrite the file [Y/n]".to_string()));
    }

    #[test]
    fn find_prompt_diagnosis_returns_none_on_ordinary_output() {
        assert_eq!(find_prompt_diagnosis("compiling…\nrunning tests\nall green\n"), None);
    }

    #[test]
    fn find_prompt_diagnosis_returns_none_on_empty_text() {
        assert_eq!(find_prompt_diagnosis(""), None);
    }

    // ─── hps-10: real herdr reply parsing, no process spawned ───────────
    //
    // These feed bodies captured live from a real `herdr` binary through
    // the exact extraction `RealHerdr` uses, so a parse bug (like the one
    // that shipped here — `agent_wait` reading `result.agent_status`
    // instead of `result.agent.agent_status`) fails a test instead of
    // hanging every `bee herding run` for 60s. `FakeHerdr::agent_wait`
    // below returns whatever a test configures, so it exercises the seam,
    // never the parse — these are the only tests that do.

    #[test]
    fn extract_agent_wait_status_reads_the_captured_live_reply() {
        // Captured from `herdr agent wait accept-solo-1 --until idle
        // --until done --timeout 200` against a real, healthy pane.
        let body = r#"{"id":"cli:agent:wait","result":{"agent":{"agent":"agy","agent_status":"done","interactive_ready":true,"name":"accept-solo-1","pane_id":"w4:p2J"},"type":"agent_info"}}"#;
        let v: Value = serde_json::from_str(body).expect("captured reply is valid JSON");
        assert_eq!(extract_agent_wait_status(&v), Some("done".to_string()));
    }

    #[test]
    fn extract_agent_wait_status_is_none_when_the_status_is_missing() {
        let v: Value = serde_json::from_str(r#"{"id":"cli:agent:wait","result":{"agent":{"name":"accept-solo-1"}}}"#).unwrap();
        assert_eq!(extract_agent_wait_status(&v), None);
    }

    #[test]
    fn extract_agent_wait_status_is_none_on_the_old_wrong_shallow_path() {
        // Guards against regressing to the shape this cell fixed: a status
        // sitting at `result.agent_status` (one level too shallow) must
        // NOT be picked up by the real extraction.
        let v: Value = serde_json::from_str(r#"{"result":{"agent_status":"done"}}"#).unwrap();
        assert_eq!(extract_agent_wait_status(&v), None);
    }

    #[test]
    fn parse_herdr_body_accepts_the_captured_agent_prompt_success_envelope() {
        // Captured from `herdr agent prompt <job> <text> --wait --until
        // working --timeout 5000` against a real, healthy pane.
        let body = br#"{"id":"cli:agent:prompt","result":{"agent":{"agent":"agy","agent_status":"working","name":"accept-solo-1"},"type":"agent_info"}}"#;
        assert!(parse_herdr_body("agent prompt", body).is_ok());
    }

    #[test]
    fn parse_herdr_body_rejects_non_json() {
        assert!(parse_herdr_body("agent wait", b"not json").is_err());
    }

    // ─── the PaneTransport seam ─────────────────────────────────────────

    struct FakeHerdr {
        own_pane: &'static str,
        /// hps-12: `pane_layout`'s stand-in — the full tab's pane list, or
        /// `None` for "layout unreadable". Defaults to a single entry for
        /// `own_pane`, matching the old fixed-rect default.
        layout: Option<Vec<PaneGeom>>,
        split_result: Result<String, String>,
        /// Every `pane_split(pane_id, direction, ratio, _)` call, in
        /// order — the seam the "split call receives the chosen parent"
        /// tests read (hps-12's parent choice, D2's ratio).
        split_calls: RefCell<Vec<(String, String, f64)>>,
        /// hps-13: what `tab_create` returns — the new tab's root pane id,
        /// or an error to prove the "refuse only when the fresh tab ALSO
        /// fails" path.
        tab_create_result: Result<String, String>,
        /// Every `tab_create(workspace, cwd, label)` call, in order — the
        /// seam an hps-13 test reads to prove the fallback fired (and, on
        /// the happy path, that no `pane_split` call went with it).
        tab_create_calls: RefCell<Vec<(String, String, String)>>,
        start_result: Result<(), String>,
        prompt_result: Result<(), String>,
        status: RefCell<Option<String>>,
        closed: RefCell<Vec<String>>,
        send_key_calls: RefCell<Vec<(String, String)>>,
        /// Pane ids `pane_alive` answers `true` for — the FakeHerdr's
        /// stand-in for `herdr pane list`'s membership set.
        alive_panes: RefCell<Vec<String>>,
        /// Every `agent_prompt(job_id, prompt)` call, in order — the seam a
        /// `--continue` test reads to prove a prompt was sent (and
        /// `start_calls` stays empty, proving `agent_start` was NOT).
        prompt_calls: RefCell<Vec<(String, String)>>,
        start_calls: RefCell<Vec<String>>,
        /// The `kind` (herdr `--kind`) `agent_start` was last called with —
        /// how a herd-registry test proves a named `--agent` resolution
        /// reached the spawn, not merely that SOME start happened.
        started_kind: RefCell<Option<String>>,
        /// The trailing args `agent_start` was last called with — how a D3
        /// override test proves the CONFIG entry's argv reached the spawn,
        /// not merely that the same-kind built-in did (`started_kind` alone
        /// cannot tell those apart when both name the same herdr kind).
        started_args: RefCell<Option<Vec<String>>>,
        /// Every `agent_wait(job_id, timeout_ms)` call, in order — proves
        /// the ready gate uses herdr's settle-aware wait (herding-prompt-stall
        /// D2), not a raw `agent_status` read. Its RETURN VALUE proxies
        /// `status` (below) unless a test wants a different value, since
        /// `agent_wait`'s fail-safe shape mirrors `agent_status`'s.
        agent_wait_calls: RefCell<Vec<(String, u64)>>,
        /// D4: what `pane_run` returns — `Ok(())` unless a test overrides
        /// it to prove the env-export-failure path.
        pane_run_result: Result<(), String>,
        /// Every `pane_run(pane_id, command)` call, in order — a D4 test
        /// reads this to prove the export line's exact content and that it
        /// went to the newly split pane.
        pane_run_calls: RefCell<Vec<(String, String)>>,
        /// D4: `pane_run` and `agent_start` calls, in order, tagged by
        /// name — the seam a D4 ordering test reads to prove the export
        /// line was sent BEFORE `agent_start`, never after.
        call_log: RefCell<Vec<&'static str>>,
        pane_text: RefCell<Option<String>>,
        /// hps-7: when set, every `pane_read` call returns this error
        /// instead of `pane_text` — the seam a "pane_read failure keeps the
        /// generic message" test uses.
        pane_read_err: RefCell<Option<String>>,
        pane_read_calls: RefCell<Vec<String>>,
        liveness_responses: RefCell<Vec<Liveness>>,
        process_info_calls: RefCell<Vec<String>>,
        /// pi-result-mailbox D6: a path `pane_split` stats the moment it is
        /// called, answering into `probe_seen` — the seam the "the marker is
        /// written BEFORE the pane spawns" test reads. Ordering claimed from
        /// source order alone is not evidence; this is. `None` (the default)
        /// stats nothing.
        probe_path: RefCell<Option<PathBuf>>,
        probe_seen: RefCell<Option<bool>>,
        pane_current_calls: RefCell<u32>,
        start_results: RefCell<Vec<Result<(), String>>>,
    }

    impl FakeHerdr {
        fn new() -> Self {
            FakeHerdr {
                own_pane: "w1:p1",
                // hps-13: 120x43 — the same roomy tab shape the live D5
                // probe measured, whose "right" split yields a 60-column
                // child (the minimum, workable) rather than a refusal.
                layout: Some(vec![PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 120, height: 43 }]),
                split_result: Ok("w1:p2".to_string()),
                split_calls: RefCell::new(Vec::new()),
                tab_create_result: Ok("w9:p1".to_string()),
                tab_create_calls: RefCell::new(Vec::new()),
                start_result: Ok(()),
                prompt_result: Ok(()),
                status: RefCell::new(Some("idle".to_string())),
                closed: RefCell::new(Vec::new()),
                send_key_calls: RefCell::new(Vec::new()),
                alive_panes: RefCell::new(vec!["w1:p2".to_string()]),
                prompt_calls: RefCell::new(Vec::new()),
                start_calls: RefCell::new(Vec::new()),
                started_kind: RefCell::new(None),
                started_args: RefCell::new(None),
                agent_wait_calls: RefCell::new(Vec::new()),
                pane_run_result: Ok(()),
                pane_run_calls: RefCell::new(Vec::new()),
                call_log: RefCell::new(Vec::new()),
                pane_text: RefCell::new(None),
                pane_read_err: RefCell::new(None),
                pane_read_calls: RefCell::new(Vec::new()),
                liveness_responses: RefCell::new(Vec::new()),
                process_info_calls: RefCell::new(Vec::new()),
                probe_path: RefCell::new(None),
                probe_seen: RefCell::new(None),
                pane_current_calls: RefCell::new(0),
                start_results: RefCell::new(Vec::new()),
            }
        }

        pub(crate) fn send_key_calls(&self) -> Vec<(String, String)> {
            self.send_key_calls.borrow().clone()
        }
    }

    impl PaneTransport for FakeHerdr {
        fn pane_current(&self) -> Result<String, String> {
            *self.pane_current_calls.borrow_mut() += 1;
            Ok(self.own_pane.to_string())
        }
        fn pane_layout(&self, _pane_id: &str) -> Option<Vec<PaneGeom>> {
            self.layout.clone()
        }
        fn pane_split(&self, pane_id: &str, direction: &str, ratio: f64, _cwd: &Path) -> Result<String, String> {
            self.split_calls.borrow_mut().push((pane_id.to_string(), direction.to_string(), ratio));
            let probe = self.probe_path.borrow().clone();
            if let Some(p) = probe {
                *self.probe_seen.borrow_mut() = Some(p.exists());
            }
            self.split_result.clone()
        }
        fn tab_create(&self, workspace: &str, cwd: &Path, label: &str) -> Result<String, String> {
            self.tab_create_calls.borrow_mut().push((
                workspace.to_string(),
                cwd.display().to_string(),
                label.to_string(),
            ));
            self.tab_create_result.clone()
        }
        fn pane_run(&self, pane_id: &str, command: &str) -> Result<(), String> {
            self.pane_run_calls.borrow_mut().push((pane_id.to_string(), command.to_string()));
            self.call_log.borrow_mut().push("pane_run");
            self.pane_run_result.clone()
        }
        fn agent_start(
            &self,
            job_id: &str,
            kind: &str,
            _pane_id: &str,
            args: &[String],
        ) -> Result<(), String> {
            self.start_calls.borrow_mut().push(job_id.to_string());
            self.call_log.borrow_mut().push("agent_start");
            *self.started_kind.borrow_mut() = Some(kind.to_string());
            *self.started_args.borrow_mut() = Some(args.to_vec());
            if !self.start_results.borrow().is_empty() {
                return self.start_results.borrow_mut().remove(0);
            }
            self.start_result.clone()
        }
        fn agent_status(&self, _job_id: &str) -> Option<String> {
            self.status.borrow().clone()
        }
        fn pane_close(&self, pane_id: &str) -> Result<(), String> {
            self.closed.borrow_mut().push(pane_id.to_string());
            Ok(())
        }
        fn pane_send_key(&self, pane_id: &str, key: &str) -> Result<(), String> {
            self.send_key_calls.borrow_mut().push((pane_id.to_string(), key.to_string()));
            self.call_log.borrow_mut().push("pane_send_key");
            Ok(())
        }
        fn agent_prompt(&self, job_id: &str, prompt: &str, _until: &str, _timeout_ms: u64) -> Result<(), String> {
            self.prompt_calls.borrow_mut().push((job_id.to_string(), prompt.to_string()));
            self.prompt_result.clone()
        }
        fn agent_wait(&self, job_id: &str, timeout_ms: u64) -> Option<String> {
            self.agent_wait_calls.borrow_mut().push((job_id.to_string(), timeout_ms));
            self.status.borrow().clone()
        }
        fn pane_alive(&self, pane_id: &str) -> bool {
            self.alive_panes.borrow().iter().any(|p| p == pane_id)
        }
        fn pane_read(&self, pane_id: &str) -> Result<String, String> {
            self.pane_read_calls.borrow_mut().push(pane_id.to_string());
            if let Some(err) = self.pane_read_err.borrow().clone() {
                return Err(err);
            }
            Ok(self.pane_text.borrow().clone().unwrap_or_default())
        }
        fn process_info(&self, pane_id: &str) -> Liveness {
            self.process_info_calls.borrow_mut().push(pane_id.to_string());
            if !self.liveness_responses.borrow().is_empty() {
                self.liveness_responses.borrow_mut().remove(0)
            } else {
                Liveness::Unknown
            }
        }
    }

    // ─── hss-2: the pane split, serialized across processes ─────────────

    /// A `PaneTransport` whose pane list is SHARED and MUTABLE — the stand-in for
    /// the one real terminal layout that concurrent `bee herding run`
    /// processes all read and all change. `pane_split` pushes the pane it
    /// creates into that list, so the NEXT `pane_layout` read counts it;
    /// the short sleep before the push is the race window an unserialized
    /// split falls into (both racers read `pane_count` 1, both answer
    /// "right"). Everything sits behind a `Mutex` instead of `FakeHerdr`'s
    /// `RefCell` so the fake is `Sync` and two threads can share it.
    struct SharedLayoutHerdr {
        panes: std::sync::Mutex<Vec<PaneGeom>>,
        /// The direction of every completed split, in the order the new
        /// pane actually appeared.
        directions: std::sync::Mutex<Vec<String>>,
        next_pane: std::sync::atomic::AtomicUsize,
    }

    impl SharedLayoutHerdr {
        fn new(root_width: u64, root_height: u64) -> Self {
            SharedLayoutHerdr {
                panes: std::sync::Mutex::new(vec![PaneGeom {
                    pane_id: "w1:p1".to_string(),
                    x: 0,
                    y: 0,
                    width: root_width,
                    height: root_height,
                }]),
                directions: std::sync::Mutex::new(Vec::new()),
                next_pane: std::sync::atomic::AtomicUsize::new(2),
            }
        }

        fn directions(&self) -> Vec<String> {
            self.directions.lock().expect("directions").clone()
        }

        fn pane(&self, pane_id: &str) -> PaneGeom {
            self.panes
                .lock()
                .expect("panes")
                .iter()
                .find(|p| p.pane_id == pane_id)
                .cloned()
                .unwrap_or_else(|| panic!("no such pane {pane_id}"))
        }

        fn panes(&self) -> Vec<PaneGeom> {
            self.panes.lock().expect("panes").clone()
        }
    }

    impl PaneTransport for SharedLayoutHerdr {
        fn pane_current(&self) -> Result<String, String> {
            Ok("w1:p1".to_string())
        }
        fn pane_layout(&self, _pane_id: &str) -> Option<Vec<PaneGeom>> {
            Some(self.panes.lock().expect("panes").clone())
        }
        fn pane_split(&self, pane_id: &str, direction: &str, ratio: f64, _cwd: &Path) -> Result<String, String> {
            // Creating a pane takes real time, and only once herdr returns
            // does the new pane show up in a layout read. Without the lock,
            // both racers spend this window on the SAME stale read.
            std::thread::sleep(Duration::from_millis(120));
            let id = format!(
                "w1:p{}",
                self.next_pane.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            );
            let mut panes = self.panes.lock().expect("panes");
            let idx = panes
                .iter()
                .position(|p| p.pane_id == pane_id)
                .ok_or_else(|| format!("no such pane {pane_id}"))?;
            // herdr's own arithmetic, measured live against 0.8.0: `ratio`
            // is the share the PARENT KEEPS, rounded to whole cells, and
            // the child takes the remainder. A `right` split divides the
            // width, a `down` split the height; the other dimension is
            // untouched.
            let split_cells = |dim: u64| -> (u64, u64) {
                let kept = (dim as f64 * ratio).round() as u64;
                let kept = kept.min(dim);
                (kept, dim - kept)
            };
            // The child's ORIGIN follows the cut: a `right` split puts it
            // just past the parent's kept columns, a `down` split just below
            // the parent's kept rows. The fake models the whole rect, so a
            // caller reading origins off this fake reads what herdr reports.
            let child = if direction == "right" {
                let (kept, given) = split_cells(panes[idx].width);
                panes[idx].width = kept;
                PaneGeom {
                    pane_id: id.clone(),
                    x: panes[idx].x + kept,
                    y: panes[idx].y,
                    width: given,
                    height: panes[idx].height,
                }
            } else {
                let (kept, given) = split_cells(panes[idx].height);
                panes[idx].height = kept;
                PaneGeom {
                    pane_id: id.clone(),
                    x: panes[idx].x,
                    y: panes[idx].y + kept,
                    width: panes[idx].width,
                    height: given,
                }
            };
            panes.push(child);
            self.directions.lock().expect("directions").push(direction.to_string());
            Ok(id)
        }
        fn tab_create(&self, _workspace: &str, _cwd: &Path, _label: &str) -> Result<String, String> {
            panic!("the hss-2 fake tab is roomy enough that no width refusal can fire")
        }
        fn pane_run(&self, _pane_id: &str, _command: &str) -> Result<(), String> {
            unreachable!("split_worker_pane never runs a command")
        }
        fn agent_start(
            &self,
            _job_id: &str,
            _kind: &str,
            _pane_id: &str,
            _args: &[String],
        ) -> Result<(), String> {
            unreachable!("split_worker_pane never starts an agent")
        }
        fn agent_status(&self, _job_id: &str) -> Option<String> {
            unreachable!("split_worker_pane never reads a status")
        }
        fn pane_close(&self, _pane_id: &str) -> Result<(), String> {
            unreachable!("split_worker_pane never closes a pane")
        }
        fn pane_send_key(&self, _pane_id: &str, _key: &str) -> Result<(), String> {
            Ok(())
        }
        fn agent_prompt(&self, _job_id: &str, _prompt: &str, _until: &str, _timeout_ms: u64) -> Result<(), String> {
            unreachable!("split_worker_pane never prompts")
        }
        fn agent_wait(&self, _job_id: &str, _timeout_ms: u64) -> Option<String> {
            unreachable!("split_worker_pane never waits on an agent")
        }
        fn pane_alive(&self, _pane_id: &str) -> bool {
            unreachable!("split_worker_pane never probes pane liveness")
        }
        fn pane_read(&self, _pane_id: &str) -> Result<String, String> {
            unreachable!("split_worker_pane never reads a pane")
        }
        fn process_info(&self, _pane_id: &str) -> Liveness {
            unreachable!("split_worker_pane never reads process info")
        }
    }

    /// A private temp main root per test — the split lock lives under
    /// `<root>/.bee/locks`, so each test needs its own.
    fn hss_temp_root(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "bee-herding-split-serialize-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).expect("temp root");
        dir
    }

    /// The exact live regression (2026-08-21): five concurrent spawns from
    /// one tab ALL split `right` (panes p3R p3S p3T p3V p3W) and worker 5
    /// died on the 180s ack wait, because every process read a layout still
    /// showing `pane_count` 1. Two threads over one shared layout and one
    /// shared main root: with the lock held across the layout read AND the
    /// split, the second thread's read already counts the first thread's
    /// pane, so the directions are `right` then `down`. Drop the lock and
    /// this asserts `["right", "right"]` instead, and fails.
    #[test]
    fn concurrent_splits_are_serialized_so_the_second_one_stacks_a_band() {
        let root = hss_temp_root("concurrent");
        let herdr = SharedLayoutHerdr::new(240, 40);
        let budget = Duration::from_secs(20);
        std::thread::scope(|s| {
            let a = s.spawn(|| split_worker_pane(&herdr, "w1:p1", &root, "job-a", &root, budget, false));
            let b = s.spawn(|| split_worker_pane(&herdr, "w1:p1", &root, "job-b", &root, budget, false));
            a.join().expect("thread a").expect("first split must succeed");
            b.join().expect("thread b").expect("second split must succeed");
        });
        assert_eq!(
            herdr.directions(),
            vec!["right".to_string(), "down".to_string()],
            "two concurrent splits must be one right and one down, never two rights"
        );
        assert!(
            !root.join(".bee").join("locks").join("herding-pane-split.lock").exists(),
            "both guards must have released the lock file"
        );
        // hss-3/D2, on top of the hss-2 serialization: the caller's own pane
        // keeps its FULL height through both spawns, and the second worker
        // landed inside the first worker's column, not beside the human.
        let own = herdr.pane("w1:p1");
        assert_eq!(own.height, 40, "the main pane is never split downward");
        assert_eq!(own.width, 160, "the main pane keeps two thirds of 240");
        for worker in herdr.panes().iter().filter(|p| p.pane_id != "w1:p1") {
            assert_eq!(worker.width, 80, "every worker sits in the one 80-column column: {worker:?}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The uat regression this cell exists for (herding-split-serialize D2):
    /// five spawns over one 173x50 tab. Before D2 the human's own pane fell
    /// from 50 rows to 13 while every worker kept 25. Now the main pane is
    /// split exactly once — a 60-column worker column on its right — and
    /// every later worker stacks DOWN inside that column, so the caller's
    /// pane stays 113x50 from first spawn to last.
    #[test]
    fn five_spawns_leave_the_callers_pane_whole_and_stack_every_worker_in_one_column() {
        let root = hss_temp_root("five-spawns");
        let herdr = SharedLayoutHerdr::new(173, 50);
        let budget = Duration::from_secs(20);
        for n in 1..=5 {
            split_worker_pane(&herdr, "w1:p1", &root, &format!("job-{n}"), &root, budget, false)
                .unwrap_or_else(|e| panic!("spawn {n} must succeed: {e}"));
        }

        assert_eq!(
            herdr.directions(),
            vec![
                "right".to_string(),
                "down".to_string(),
                "down".to_string(),
                "down".to_string(),
                "down".to_string(),
            ],
            "the main pane is split exactly once; every later worker stacks down"
        );
        let own = herdr.pane("w1:p1");
        assert_eq!(own.height, 50, "the caller's pane keeps its FULL height through all five spawns");
        assert_eq!(own.width, 113, "and the larger share of the width");

        let workers: Vec<PaneGeom> = herdr.panes().into_iter().filter(|p| p.pane_id != "w1:p1").collect();
        assert_eq!(workers.len(), 5, "five spawns, five worker panes");
        for worker in &workers {
            assert_eq!(worker.width, MIN_PANE_WIDTH, "every worker lands in the 60-column right-hand column: {worker:?}");
        }
        // The column's heights partition the tab's 50 rows exactly — the
        // workers stack, they never overlap the main pane.
        assert_eq!(workers.iter().map(|w| w.height).sum::<u64>(), 50);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Fail OPEN on a busy budget: a lock the caller cannot take inside its
    /// wait budget warns and splits anyway. A spawn that never happens is
    /// worse than a mis-directed one.
    #[test]
    fn a_busy_split_lock_still_splits_once_the_budget_is_spent() {
        let root = hss_temp_root("busy");
        // A live-pid, fresh-mtime holder: never stale, so the budget runs
        // out with the lock still held.
        let held = split_lock::acquire(&root, "job-holder", Duration::from_millis(50))
            .expect("holder acquire")
            .expect("holder holds");
        let herdr = SharedLayoutHerdr::new(240, 40);
        let pane = split_worker_pane(
            &herdr,
            "w1:p1",
            &root,
            "job-queued",
            &root,
            Duration::from_millis(150),
            false,
        )
        .expect("a busy lock must never fail the spawn");
        assert_eq!(pane, "w1:p2");
        assert_eq!(herdr.directions(), vec!["right".to_string()]);
        drop(held);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Fail OPEN on a broken lock: a main root whose `.bee` is a FILE means
    /// the locks directory can never be created, so `acquire` returns
    /// `Err`. The split still happens.
    #[test]
    fn an_unusable_lock_directory_still_splits() {
        let root = hss_temp_root("unusable");
        std::fs::write(root.join(".bee"), b"not a directory").expect("write .bee as a file");
        let herdr = SharedLayoutHerdr::new(240, 40);
        let pane = split_worker_pane(
            &herdr,
            "w1:p1",
            &root,
            "job-broken",
            &root,
            Duration::from_millis(150),
            false,
        )
        .expect("a broken lock must never fail the spawn");
        assert_eq!(pane, "w1:p2");
        assert_eq!(herdr.directions(), vec!["right".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Every method panics — proves a code path never touches `PaneTransport` at
    /// all (used for `--dry-run`: D1's "spawns no process" claim).
    struct PanicHerdr;
    impl PaneTransport for PanicHerdr {
        fn pane_current(&self) -> Result<String, String> {
            panic!("dry-run must never call PaneTransport::pane_current")
        }
        fn pane_layout(&self, _pane_id: &str) -> Option<Vec<PaneGeom>> {
            panic!("dry-run must never call PaneTransport::pane_layout")
        }
        fn pane_split(&self, _pane_id: &str, _direction: &str, _ratio: f64, _cwd: &Path) -> Result<String, String> {
            panic!("dry-run must never call PaneTransport::pane_split")
        }
        fn tab_create(&self, _workspace: &str, _cwd: &Path, _label: &str) -> Result<String, String> {
            panic!("dry-run must never call PaneTransport::tab_create")
        }
        fn pane_run(&self, _pane_id: &str, _command: &str) -> Result<(), String> {
            panic!("dry-run must never call PaneTransport::pane_run")
        }
        fn agent_start(
            &self,
            _job_id: &str,
            _kind: &str,
            _pane_id: &str,
            _args: &[String],
        ) -> Result<(), String> {
            panic!("dry-run must never call PaneTransport::agent_start")
        }
        fn agent_status(&self, _job_id: &str) -> Option<String> {
            panic!("dry-run must never call PaneTransport::agent_status")
        }
        fn pane_close(&self, _pane_id: &str) -> Result<(), String> {
            panic!("dry-run must never call PaneTransport::pane_close")
        }
        fn pane_send_key(&self, _pane_id: &str, _key: &str) -> Result<(), String> {
            panic!("dry-run must never call PaneTransport::pane_send_key")
        }
        fn agent_prompt(&self, _job_id: &str, _prompt: &str, _until: &str, _timeout_ms: u64) -> Result<(), String> {
            panic!("dry-run must never call PaneTransport::agent_prompt")
        }
        fn agent_wait(&self, _job_id: &str, _timeout_ms: u64) -> Option<String> {
            panic!("dry-run must never call PaneTransport::agent_wait")
        }
        fn pane_alive(&self, _pane_id: &str) -> bool {
            panic!("dry-run must never call PaneTransport::pane_alive")
        }
        fn pane_read(&self, _pane_id: &str) -> Result<String, String> {
            panic!("dry-run must never call PaneTransport::pane_read")
        }
        fn process_info(&self, _pane_id: &str) -> Liveness {
            panic!("dry-run must never call PaneTransport::process_info")
        }
    }

    fn test_options(main_root: &Path, dry_run: bool) -> Options {
        Options {
            task: "do the thing".to_string(),
            cwd: main_root.join("work"),
            job_id: "job-1".to_string(),
            idle_timeout_secs: 3_600,
            ceiling_secs: 3_600,
            close_always: false,
            main_root: main_root.to_path_buf(),
            json: true,
            dry_run,
            is_continue: false,
            ready_wait_secs: 60,
            agent: None,
            expertise: Vec::new(),
            has_explicit_expertise: false,
            nickname: "job-1".to_string(),
            cell_id: None,
            feature: None,
            role: None,
            seat: None,
            inbox_session: None,
            pane_env_passthrough: BTreeMap::new(),
            caller_is_worker: false,
            no_pane: false,
            question_of: None,
            question_round: 0,
            allow_question: true,
            read_only: false,
            claude_session: None,
            dispatch_pane: None,
        }
    }

    /// Writes a job.json + result-N.json pair matching what a real spawn
    /// (`execute_new`) and a real worker would have left behind, so a
    /// `--continue` test can start from "round N already finished" without
    /// running the whole spawn path first.
    fn seed_job(main_root: &Path, job_id: &str, pane_id: &str, round: u32) {
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": job_id,
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": round,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "pane_id": pane_id,
            "kind": "claude",
        });
        std::fs::write(mailbox::job_path(&bee_dir, job_id), serde_json::to_string(&job).unwrap()).unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, job_id, round),
            r#"{"status":"done","summary":"round done","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
    }

    /// Writes an empty round-N ack file into the job's mailbox — enough for
    /// `deliver_pointer`'s `ack_present()` check to see delivery as already
    /// confirmed in a single send, so a test exercising `wait_for_round`'s
    /// OWN timing (not delivery) never trips the bounded-resend loop's real
    /// sleep (herding-prompt-stall D4).
    fn seed_ack(main_root: &Path, job_id: &str, round: u32) {
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(mailbox::ack_path(&bee_dir, job_id, round), "{}").unwrap();
    }

    fn wait_for_pane_stamp(bee_dir: &Path, job_id: &str) {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < deadline {
            if let crate::fsutil::ReadJson::Parsed(v) = crate::fsutil::read_json(&mailbox::job_path(bee_dir, job_id))
                && v.get("pane_id").is_some()
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("execute never stamped the pane into job.json");
    }

    /// herding-activity-hook D2: writes the activity record the pane's own
    /// `activity` hook would write — the same field set, so a test never
    /// asserts against a shape the hook does not produce.
    fn seed_activity(bee_dir: &Path, job_id: &str, state: &str, round: u32, at: &str) {
        std::fs::create_dir_all(mailbox::mailbox_dir(bee_dir, job_id)).unwrap();
        std::fs::write(
            mailbox::activity_path(bee_dir, job_id),
            format!(
                r#"{{"state":"{state}","event":"PreToolUse","tool_name":"Bash","at":"{at}","job_id":"{job_id}","round":{round}}}"#
            ),
        )
        .unwrap();
    }

    fn continue_options(main_root: &Path, dry_run: bool) -> Options {
        Options {
            task: "round 2: keep going".to_string(),
            cwd: main_root.join("work"),
            job_id: "job-1".to_string(),
            idle_timeout_secs: 3_600,
            ceiling_secs: 3_600,
            close_always: false,
            main_root: main_root.to_path_buf(),
            json: true,
            dry_run,
            is_continue: true,
            ready_wait_secs: 60,
            agent: None,
            expertise: Vec::new(),
            has_explicit_expertise: false,
            nickname: "job-1".to_string(),
            cell_id: None,
            feature: None,
            role: None,
            seat: None,
            inbox_session: None,
            pane_env_passthrough: BTreeMap::new(),
            caller_is_worker: false,
            no_pane: false,
            question_of: None,
            question_round: 0,
            allow_question: true,
            read_only: false,
            claude_session: None,
            dispatch_pane: None,
        }
    }

    #[test]
    fn dry_run_writes_job_json_renders_the_brief_and_touches_no_herdr() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), true);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::DryRun(brief) => {
                assert!(brief.contains("do the thing"), "brief missing the task text:\n{brief}");
                assert!(
                    brief.contains(&opts.cwd.display().to_string()),
                    "brief missing the absolute worktree root:\n{brief}"
                );
            }
            other => panic!("expected DryRun, got {other:?}"),
        }
        assert!(result.pane_id.is_none());
        assert!(!result.closed_pane);

        let job_file_path = mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id);
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_file_path).unwrap()).unwrap();
        assert_eq!(job["job_id"], "job-1");
        assert_eq!(job["task"], "do the thing");
        assert_eq!(job["round"], 1);
    }

    // ─── tmux-herding-transport D1: which transport `run` builds ─────────

    #[test]
    fn transport_select_herdr_kind_builds_the_herdr_transport() {
        // The absent-key default. `herding.tmux.*` may even be present —
        // the KIND decides, nothing else.
        let cfg = serde_json::json!({"herding": {"tmux": {"quiet_cycles": 9}}});
        assert_eq!(select_transport(TransportKind::Herdr, &cfg).name(), "herdr");
        assert_eq!(select_transport(TransportKind::Herdr, &Value::Null).name(), "herdr");
    }

    #[test]
    fn transport_select_tmux_kind_builds_the_tmux_transport() {
        let cfg = serde_json::json!({"herding": {"transport": "tmux"}});
        assert_eq!(select_transport(TransportKind::Tmux, &cfg).name(), "tmux");
    }

    #[test]
    fn transport_select_run_refuses_an_illegal_value_before_any_split() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        std::fs::create_dir_all(&bee_dir).unwrap();
        std::fs::write(bee_dir.join("config.json"), r#"{"herding":{"transport":"nope"}}"#).unwrap();

        // The message `run` prints on stderr, read through the same helper
        // `run` calls: it names BOTH legal spellings so the typo is fixable
        // from the refusal alone.
        let msg = match transport_for_run(tmp.path()) {
            Err(m) => m,
            Ok(t) => panic!("an illegal transport must refuse, got {}", t.name()),
        };
        assert!(msg.contains("herdr"), "refusal must name herdr: {msg}");
        assert!(msg.contains("tmux"), "refusal must name tmux: {msg}");

        // And the verb itself fails before ANY side effect — no job file, no
        // mailbox, and (by construction, since `execute` never runs) no split.
        let root = tmp.path().display().to_string();
        let exit = run(&["--task", "do the thing", "--job-id", "job-1", "--main-root", &root, "--json"]);
        assert_eq!(exit, ExitCode::FAILURE);
        assert!(!bee_dir.join("mailbox").exists(), "the refusal must not create the mailbox tree");
        assert!(!mailbox::job_path(&bee_dir, "job-1").exists(), "the refusal must not write job.json");
    }

    #[test]
    fn run_refuses_at_the_depth_limit_before_any_side_effect() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        std::fs::create_dir_all(&bee_dir).unwrap();
        std::fs::write(bee_dir.join("config.json"), r#"{"herding":{"limits":{"depth":0}}}"#).unwrap();
        let root = tmp.path().display().to_string();
        let exit = run(&[
            "--task", "do the thing",
            "--job-id", "job-limits-1",
            "--main-root", &root,
            "--no-pane",
            "--dry-run",
            "--json",
        ]);
        assert_eq!(exit, ExitCode::FAILURE, "a depth limit of 0 must refuse a fresh run");
        assert!(
            !mailbox::job_path(&bee_dir, "job-limits-1").exists(),
            "the limits refusal must not write job.json"
        );
    }

    #[test]
    fn spawn_failure_closes_the_pane_it_just_split() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        fake.start_result = Err("herdr: agent kind unrecognised".to_string());
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::SpawnFailed(_)), "got {:?}", result.outcome);
        assert_eq!(fake.closed.borrow().as_slice(), ["w1:p2"]);
        assert!(result.closed_pane);
    }

    #[test]
    fn a_fresh_spawn_splits_the_roomiest_sibling_pane_not_the_callers_own() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        // Caller's own pane is down to 30; a sibling worker pane holds 130.
        // D2 excludes the caller's own pane outright, so the split targets
        // the sibling and goes "down", and the child keeps all 130
        // columns — hps-13's roomy-tab case, with no narrowing at all.
        fake.layout = Some(vec![
            PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 30, height: 43 },
            PaneGeom { pane_id: "w1:p9".to_string(), x: 0, y: 0, width: 130, height: 43 },
        ]);
        seeded_result_dir(&tmp.path().join(".bee"), &opts.job_id);

        let result = execute(&opts, &fake);

        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(
            fake.split_calls.borrow().as_slice(),
            [("w1:p9".to_string(), "down".to_string(), DOWN_SPLIT_RATIO)],
            "the split must target the roomiest sibling, not the caller's own w1:p1"
        );
        assert!(fake.tab_create_calls.borrow().is_empty(), "a roomy tab must never open a fresh one");
    }

    #[test]
    fn a_fresh_spawn_with_no_roomy_pane_opens_a_fresh_tab_and_uses_its_root_pane_unsplit() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        // Every pane in the tab is too narrow to split into a usable
        // child — the fresh-tab fallback fires instead of a refusal.
        fake.layout = Some(vec![PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 30, height: 43 }]);
        fake.tab_create_result = Ok("w9:p1".to_string());
        seeded_result_dir(&tmp.path().join(".bee"), &opts.job_id);

        let result = execute(&opts, &fake);

        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(
            fake.tab_create_calls.borrow().as_slice(),
            [("w1".to_string(), opts.cwd.display().to_string(), opts.job_id.clone())],
            "tab_create must get the caller's own workspace, the run's --cwd, and a label naming the job"
        );
        assert!(fake.split_calls.borrow().is_empty(), "the fresh tab's root pane is used with no split call");
        assert_eq!(result.pane_id.as_deref(), Some("w9:p1"), "the new tab's root pane becomes the worker's pane");
    }

    #[test]
    fn a_fresh_spawn_refuses_only_when_the_fresh_tab_attempt_also_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        fake.layout = Some(vec![PaneGeom { pane_id: "w1:p1".to_string(), x: 0, y: 0, width: 15, height: 43 }]);
        fake.tab_create_result = Err("herdr: no free workspace slot".to_string());

        let result = execute(&opts, &fake);

        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                // One pane, so a first split: 15 columns halve to the
                // 7-column child the refusal names.
                assert!(msg.contains("w1:p1") && msg.contains("7") && msg.contains("60"), "{msg}");
                assert!(msg.contains("no free workspace slot"), "must name why the fresh tab failed too: {msg}");
            }
            other => panic!("expected SpawnFailed(narrow pane + failed fresh tab), got {other:?}"),
        }
        assert!(!fake.tab_create_calls.borrow().is_empty(), "a fresh tab must be attempted before refusing");
        assert!(fake.split_calls.borrow().is_empty(), "a refused parent must never be split");
        assert!(fake.start_calls.borrow().is_empty(), "a refused parent must never start an agent");
        assert!(result.pane_id.is_none());
    }

    #[test]
    fn start_retry_survives_a_busy_shell_then_succeeds() {
        let calls = std::cell::RefCell::new(0u32);
        let out = start_with_retry(
            &mut || {
                *calls.borrow_mut() += 1;
                if *calls.borrow() <= 2 {
                    Err("herdr agent start x exited 1: {\"error\":{\"code\":\"agent_pane_busy\",\"message\":\"agent target pane w1:p9 is not an available shell\"}}".to_string())
                } else {
                    Ok(())
                }
            },
            &mut |_d| {},
            &mut || {},
        );
        assert!(out.is_ok());
        assert_eq!(*calls.borrow(), 3, "two busy refusals then success");
    }

    #[test]
    fn start_retry_never_retries_a_non_busy_error() {
        let calls = std::cell::RefCell::new(0u32);
        let out = start_with_retry(
            &mut || {
                *calls.borrow_mut() += 1;
                Err("herdr agent start x exited 1: unknown kind".to_string())
            },
            &mut |_d| {},
            &mut || {},
        );
        assert!(out.is_err());
        assert_eq!(*calls.borrow(), 1, "a non-busy error fails immediately");
    }

    #[test]
    fn start_retry_exhaustion_names_the_attempts_and_keeps_spawn_failure_shape() {
        let out = start_with_retry(
            &mut || Err("agent_pane_busy: still booting".to_string()),
            &mut |_d| {},
            &mut || {},
        );
        let err = out.unwrap_err();
        assert!(err.contains("start attempts"), "{err}");
        // the caller's existing failure arm closes the pane — proven by the
        // pre-existing spawn_failure_closes_the_pane_it_just_split test,
        // which now flows through start_with_retry with a non-busy error.
    }

    #[test]
    fn a_pinned_dispatch_pane_holds_every_spawn_while_the_focus_moves() {
        let tmp = tempfile::tempdir().unwrap();
        let mut fake = FakeHerdr::new();
        fake.own_pane = "w1:p7";
        fake.layout = None;
        for job in ["job-1", "job-2"] {
            let mut opts = test_options(tmp.path(), false);
            opts.job_id = job.to_string();
            opts.nickname = job.to_string();
            opts.dispatch_pane = Some("w1:p1".to_string());
            seeded_result_dir(&tmp.path().join(".bee"), job);
            let result = execute(&opts, &fake);
            assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        }
        let parents: Vec<String> = fake.split_calls.borrow().iter().map(|c| c.0.clone()).collect();
        assert_eq!(parents, ["w1:p1", "w1:p1"]);
        assert_eq!(*fake.pane_current_calls.borrow(), 0);
    }

    #[test]
    fn dispatch_pane_parses_and_rides_the_detached_runner_args() {
        let opts = parse_options(&["--task", "t", "--main-root", ".", "--dispatch-pane", "w1:p1"]).unwrap();
        assert_eq!(opts.dispatch_pane.as_deref(), Some("w1:p1"));
        let bare = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
        assert_eq!(bare.dispatch_pane, None);
        let (args, _) = runner_args(&["--task", "t", "--main-root", "."], "job-9", Some("w1:p1"));
        let reparsed: Vec<&str> = args.iter().skip(2).map(String::as_str).collect();
        assert_eq!(parse_options(&reparsed).unwrap().dispatch_pane.as_deref(), Some("w1:p1"));
        let (args, _) = runner_args(&["--task", "t", "--main-root", "."], "job-9", None);
        assert!(!args.iter().any(|a| a == "--dispatch-pane"), "{args:?}");
    }

    #[test]
    fn start_retry_clears_the_input_between_busy_refusals_and_never_after_the_last() {
        let busy = "agent_pane_busy: still booting";
        let log = std::cell::RefCell::new(Vec::<&str>::new());
        let calls = std::cell::RefCell::new(0u32);
        let out = start_with_retry(
            &mut || {
                log.borrow_mut().push("start");
                *calls.borrow_mut() += 1;
                if *calls.borrow() <= 2 { Err(busy.to_string()) } else { Ok(()) }
            },
            &mut |_d| {},
            &mut || log.borrow_mut().push("clear"),
        );
        assert!(out.is_ok());
        assert_eq!(*log.borrow(), ["start", "clear", "start", "clear", "start"]);

        log.borrow_mut().clear();
        let out = start_with_retry(
            &mut || {
                log.borrow_mut().push("start");
                Err(busy.to_string())
            },
            &mut |_d| {},
            &mut || log.borrow_mut().push("clear"),
        );
        assert!(out.is_err());
        let log = log.borrow();
        assert_eq!(log.iter().filter(|e| **e == "start").count(), START_RETRY_ATTEMPTS as usize);
        assert_eq!(log.iter().filter(|e| **e == "clear").count(), START_RETRY_ATTEMPTS as usize - 1);
        assert_eq!(log.last(), Some(&"start"));
    }

    #[test]
    fn a_busy_first_start_clears_the_new_panes_input_before_the_second_start() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeHerdr::new();
        fake.start_results.borrow_mut().push(Err("agent_pane_busy: still booting".to_string()));
        seeded_result_dir(&tmp.path().join(".bee"), &opts.job_id);

        let result = execute(&opts, &fake);

        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        let log = fake.call_log.borrow();
        let starts: Vec<usize> = log.iter().enumerate().filter(|(_, c)| **c == "agent_start").map(|(i, _)| i).collect();
        assert_eq!(starts.len(), 2, "{log:?}");
        let clear = log.iter().position(|c| *c == "pane_send_key").expect("a clear before the retry");
        assert!(starts[0] < clear && clear < starts[1], "{log:?}");
        assert_eq!(fake.send_key_calls()[0], ("w1:p2".to_string(), "ctrl+u".to_string()));
    }

    #[test]
    fn deliver_pointer_succeeds_in_one_send_when_the_ack_already_shows() {
        // herding-prompt-stall D4: the worker's ack file is the receipt
        // now, not herdr's own "working" transition — an ack already
        // present right after the send needs no resend.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || true,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 1, "exactly one send when the ack already shows");
    }

    #[test]
    fn deliver_pointer_retries_a_stall_and_delivers_on_the_next_send() {
        // D6 (hps-14): a stall proves the submission had not landed AT THAT
        // INSTANT, not that it never will — it joins the same bounded retry
        // the ready-with-no-ack path already uses instead of ending the run
        // on the first occurrence.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                if *sent.borrow() == 1 {
                    Err("herdr agent prompt job-1 exited 1: agent_prompt_stalled: no observed change within \
                         5000ms"
                        .to_string())
                } else {
                    Ok(())
                }
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || *sent.borrow() >= 2, // ack shows once the resend lands
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 2, "the stall is retried, not fatal — one resend then delivered");
    }

    #[test]
    fn is_agent_prompt_stalled_matches_the_captured_live_stalled_body() {
        // hps-11: parse-level pin over the exact body captured live
        // (docs/history/herding-prompt-stall/CONTEXT.md) — no process spawned.
        let body = r#"{"error":{"code":"agent_prompt_stalled","message":"agent prompt produced no observed state change within 5000 ms; status is idle and state_change_seq remained 771"},"id":"cli:agent:prompt"}"#;
        assert!(is_agent_prompt_stalled(body));
        assert!(!is_agent_prompt_timeout(body));
    }

    #[test]
    fn is_agent_prompt_timeout_matches_the_captured_live_timeout_body() {
        // hps-11: parse-level pin over the exact body captured live —
        // `--timeout 5000` on a healthy pane — no process spawned.
        let body = r#"{"error":{"code":"timeout","message":"timed out waiting for agent status"}}"#;
        assert!(is_agent_prompt_timeout(body));
        assert!(!is_agent_prompt_stalled(body));
    }

    #[test]
    fn deliver_pointer_falls_through_to_the_ack_poll_on_a_herdr_timeout_reply() {
        // hps-11: a `timeout` reply means the submission WAS made — unlike
        // agent_prompt_stalled it must NOT abort delivery. It polls for the
        // ack exactly as a successful send would, never resending blind.
        let sent = std::cell::RefCell::new(0u32);
        let polls = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Err(r#"{"error":{"code":"timeout","message":"timed out waiting for agent status"}}"#.to_string())
            },
            &mut || Some("working".to_string()),
            &mut || false,
            &mut || {
                *polls.borrow_mut() += 1;
                *polls.borrow() >= 2
            },
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 1, "exactly one send — a timeout reply is never resent blind");
    }

    #[test]
    fn deliver_pointer_rescues_a_stalled_send_when_the_result_already_landed() {
        // The result_present() escape survives D4: an ultra-fast round can
        // write its result before herdr ever observes the "working"
        // transition.
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| Err("agent_prompt_stalled: no observed change".to_string()),
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || false,
            &mut || true,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
    }

    #[test]
    fn deliver_pointer_rescues_a_stalled_send_when_the_ack_already_landed() {
        // D4: the ack file is its own escape for a stalled send, the same
        // shape as the pre-existing result_present() escape.
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| Err("agent_prompt_stalled: no observed change".to_string()),
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || true,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
    }

    #[test]
    fn deliver_pointer_surfaces_a_transport_error_distinctly_from_a_stall() {
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| Err("could not spawn herdr: No such file or directory".to_string()),
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        match out {
            Err(DeliveryError::Transport(e)) => assert!(e.contains("could not spawn herdr"), "{e}"),
            other => panic!("expected DeliveryError::Transport, got {other:?}"),
        }
    }

    #[test]
    fn deliver_pointer_refuses_fast_when_the_pane_is_already_blocked() {
        // D3: blocked ends the delivery wait at once — never sent into a
        // pane that is waiting on an unrelated question.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("blocked".to_string()),
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(matches!(out, Err(DeliveryError::Blocked)), "{out:?}");
        assert_eq!(*sent.borrow(), 0, "never sends into an already-blocked pane");
    }

    #[test]
    fn deliver_pointer_resends_bounded_while_neither_ack_nor_result_appears() {
        // D4: the send is idempotent — herdr keeps observing "working" but
        // neither the ack nor the result ever shows, so the pointer is
        // resent, bounded, never infinite.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(
            matches!(
                out,
                Err(DeliveryError::NeverAcked { bound: NeverAckedBound::ResendAttempts, attempts: DELIVERY_RESEND_ATTEMPTS })
            ),
            "{out:?}"
        );
        assert_eq!(*sent.borrow(), DELIVERY_RESEND_ATTEMPTS, "bounded, not infinite");
    }

    #[test]
    fn deliver_pointer_succeeds_once_the_ack_appears_after_a_resend() {
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || *sent.borrow() >= 3, // ack shows on the 3rd send
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 3, "stops resending the moment the ack shows");
    }

    #[test]
    fn deliver_pointer_stops_resending_the_instant_the_pane_goes_blocked_mid_resend() {
        // D3/D4: a blocked observation mid-resend must not be swallowed by
        // another attempt — it ends the wait at once, same as on the very
        // first check.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || if *sent.borrow() >= 1 { Some("blocked".to_string()) } else { Some("idle".to_string()) },
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(matches!(out, Err(DeliveryError::Blocked)), "{out:?}");
        assert_eq!(*sent.borrow(), 1, "must not send again once blocked shows up between attempts");
    }

    #[test]
    fn deliver_pointer_retries_past_a_stall_appearing_mid_resend() {
        // D6 (hps-14): a stall mid-resend is retried like any other — it
        // must not end the run early, unlike `blocked` which still does.
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                if *sent.borrow() == 3 {
                    Err("agent_prompt_stalled: no observed change".to_string())
                } else {
                    Ok(())
                }
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || *sent.borrow() >= 4, // ack shows only after the send past the stall
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 4, "the stall does not end the run — it is retried like any other resend");
    }

    #[test]
    fn deliver_pointer_exhausts_the_resend_bound_when_every_send_stalls() {
        // D6 (hps-14): a stall every single time still ends as a terminal
        // error once the resend bound is spent — but its wording says every
        // submission stalled, distinct from `NeverAcked`'s "kept going
        // ready with no ack": the reader can tell "the agent never took the
        // text" from "the agent took it and never acked".
        let sent = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Err("agent_prompt_stalled: no observed change".to_string())
            },
            &mut || Some("idle".to_string()),
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        match &out {
            Err(DeliveryError::NeverDelivered { attempts }) => {
                assert_eq!(*attempts, DELIVERY_RESEND_ATTEMPTS);
            }
            other => panic!("expected DeliveryError::NeverDelivered, got {other:?}"),
        }
        let msg = out.unwrap_err().to_string();
        assert!(msg.contains("every submission stalled"), "{msg}");
        assert!(!msg.contains("kept going ready with no ack"), "{msg}");
        assert_eq!(*sent.borrow(), DELIVERY_RESEND_ATTEMPTS, "bounded, not infinite");
    }

    #[test]
    fn deliver_pointer_polls_a_working_agent_to_ack_with_exactly_one_send() {
        // hps-6: a worker that is `working` and has not acked yet is
        // healthy — it gets polled, never resent, no matter how many ticks
        // it takes to write its ack.
        let sent = std::cell::RefCell::new(0u32);
        let polls = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("working".to_string()),
            &mut || false,
            &mut || {
                *polls.borrow_mut() += 1;
                *polls.borrow() >= 5 // ack shows only after a few poll ticks
            },
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 1, "a working agent is polled, never resent");
    }

    #[test]
    fn deliver_pointer_resends_only_once_the_agent_goes_ready_with_still_no_ack() {
        // hps-6: `working` is healthy and burns no resend; the pointer is
        // resent only once the agent settles back to `idle`/`done` with the
        // ack still missing — the actual signature of a dropped submission.
        let sent = std::cell::RefCell::new(0u32);
        let poll = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || {
                *poll.borrow_mut() += 1;
                if *poll.borrow() < 3 { Some("working".to_string()) } else { Some("idle".to_string()) }
            },
            &mut || false,
            &mut || *sent.borrow() >= 2, // ack shows only after the resend
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 2, "exactly one resend, triggered only by the return to ready with no ack");
    }

    #[test]
    fn deliver_pointer_expires_the_ack_wait_budget_distinct_from_the_resend_bound() {
        // hps-6: the agent stays `working` forever (healthy — never
        // triggers a resend), so only the wall-clock ack-wait budget, not
        // the resend bound, can end this wait.
        let sent = std::cell::RefCell::new(0u32);
        let calls = std::cell::RefCell::new(0i64);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Ok(())
            },
            &mut || Some("working".to_string()),
            &mut || false,
            &mut || false,
            &mut || false,
            &mut |_d| {},
            &mut || {
                let mut c = calls.borrow_mut();
                *c += 1;
                if *c == 1 { 0 } else { (ACK_WAIT_BUDGET_SECS as i64) * 1000 + 1 }
            },
        );
        match out {
            Err(DeliveryError::NeverAcked { bound: NeverAckedBound::AckWaitBudget, attempts }) => {
                assert_eq!(attempts, 1, "the budget expires after the single healthy send")
            }
            other => panic!("expected NeverAcked{{AckWaitBudget}}, got {other:?}"),
        }
        assert_eq!(*sent.borrow(), 1, "never resends while status stays working — only the budget ends it");
    }

    // ── the activity record ahead of the screen classifier (D3) ──────────

    #[test]
    fn a_blocked_activity_record_ends_the_ready_gate_even_when_the_screen_reads_idle() {
        // D3, the whole point of the feature: herdr reports the pane `idle`
        // (FakeHerdr's default) while the agent actually sits behind a trust
        // dialog — the exact live miss herding-prompt-stall D5 recorded. The
        // agent's own hook says `blocked`, so the wait ends at once instead
        // of burning the ready-wait ceiling and sending the pointer into it.
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        seed_activity(&main_root.join(".bee"), &opts.job_id, "blocked", 1, &chrono::Utc::now().to_rfc3339());
        let fake = FakeHerdr::new();

        let result = execute(&opts, &fake);

        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("is blocked"), "{msg}"),
            other => panic!("expected SpawnFailed(blocked), got {other:?}"),
        }
        assert!(fake.prompt_calls.borrow().is_empty(), "the pointer is never sent into a blocked pane");
        assert!(!result.closed_pane, "a blocked pane is kept for the person who has to answer it");
    }

    #[test]
    fn an_activity_working_record_makes_a_stalled_submission_count_as_observed() {
        // D3: `working` satisfies the submit-observed check. herdr saw no
        // lifecycle change and called it a stall, but the agent's own hook
        // says it is working — so the submission DID land, and resending
        // would type a second pointer into a worker already reading the
        // brief. Contrast
        // `deliver_pointer_exhausts_the_resend_bound_when_every_send_stalls`,
        // the identical stall with no activity record: that one resends.
        let sent = std::cell::RefCell::new(0u32);
        let polls = std::cell::RefCell::new(0u32);
        let out = deliver_pointer(
            "Read the file /x/brief-1.txt and follow its instructions exactly.",
            &mut |_p| {
                *sent.borrow_mut() += 1;
                Err("agent_prompt_stalled: no observed change".to_string())
            },
            &mut || Some("working".to_string()),
            &mut || true,
            &mut || {
                *polls.borrow_mut() += 1;
                *polls.borrow() >= 3 // the ack lands a few poll ticks later
            },
            &mut || false,
            &mut |_d| {},
            &mut || 0,
        );
        assert!(out.is_ok(), "{out:?}");
        assert_eq!(*sent.borrow(), 1, "the hook's own `working` is the observation herdr missed — never resent");
    }

    #[test]
    fn status_with_activity_answers_only_the_two_states_d3_names() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let at = chrono::Utc::now().to_rfc3339();
        // `done` is the fallback answer throughout, so any row whose want is
        // `done` is a row that fell through to the screen classifier.
        for (state, want, working) in [
            ("blocked", "blocked", false),
            ("waiting_input", "blocked", false),
            ("working", "working", true),
            ("idle", "done", false),
            ("exited", "done", false),
        ] {
            seed_activity(&bee_dir, "job-1", state, 1, &at);
            let got = status_with_activity(&bee_dir, "job-1", 1, now_ms(), &mut || Some("done".to_string()));
            assert_eq!(got.as_deref(), Some(want), "state {state}");
            assert_eq!(activity_says_working(&bee_dir, "job-1", 1, now_ms()), working, "state {state}");
        }
    }

    #[test]
    fn status_with_activity_falls_back_when_the_record_is_stale_or_from_an_older_round() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let fallback_idle = |round: u32| {
            status_with_activity(&bee_dir, "job-1", round, now_ms(), &mut || Some("idle".to_string()))
        };

        seed_activity(&bee_dir, "job-1", "blocked", 2, &chrono::Utc::now().to_rfc3339());
        assert_eq!(fallback_idle(2).as_deref(), Some("blocked"), "fresh and on-round: the hook answers");
        assert_eq!(fallback_idle(3).as_deref(), Some("idle"), "D2: a record from an older round is fenced out");

        let stale = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 60);
        seed_activity(&bee_dir, "job-1", "blocked", 2, &stale.to_rfc3339());
        assert_eq!(fallback_idle(2).as_deref(), Some("idle"), "a stale record is a dead hook, not a blocked agent");
    }

    #[test]
    fn status_with_activity_is_exactly_the_fallback_with_no_record() {
        // The hookless agent kind, and the whole repo before this feature:
        // every answer the screen classifier gives passes through unchanged,
        // including `None`.
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        for answer in [None, Some("idle".to_string()), Some("done".to_string()), Some("blocked".to_string())] {
            let want = answer.clone();
            let got = status_with_activity(&bee_dir, "job-1", 1, now_ms(), &mut || answer.clone());
            assert_eq!(got, want);
        }
        assert!(!activity_says_working(&bee_dir, "job-1", 1, now_ms()), "no record is never a working observation");
    }

    #[test]
    fn ready_wait_accepts_idle_and_only_then() {
        // herding-run-ready-wait D1, injected clock: status None for the
        // first two polls (booting — the smoke's lost-brief window), idle on
        // the third. No real sleep.
        let mut clock = 0i64;
        let statuses = std::cell::RefCell::new(vec![None, None, Some("idle".to_string())]);
        let mut polls = 0u32;
        let ready = wait_for_agent_ready(
            60,
            Duration::from_millis(500),
            || {
                polls += 1;
                let mut v = statuses.borrow_mut();
                if v.is_empty() { Some("idle".to_string()) } else { v.remove(0) }
            },
            |_| {},
            || {
                clock += 500;
                clock
            },
        );
        assert_eq!(ready, ReadyOutcome::Ready);
        assert_eq!(polls, 3, "ready only on the third status read");
    }

    #[test]
    fn ready_wait_accepts_done_the_same_as_idle() {
        // herding-prompt-stall D2: `done` is the normal resting state of a
        // never-focused, --no-focus-split bee worker pane — not a rejection.
        let mut clock = 0i64;
        let ready = wait_for_agent_ready(
            60,
            Duration::from_millis(500),
            || Some("done".to_string()),
            |_| {},
            || {
                clock += 500;
                clock
            },
        );
        assert_eq!(ready, ReadyOutcome::Ready);
    }

    #[test]
    fn ready_wait_rejects_working_status_until_idle_or_done() {
        // When an agent process is booting or updating, herdr may report
        // "working". Ready-wait must not accept "working" as ready for
        // input; it must wait until the agent settles into idle or done.
        let mut clock = 0i64;
        let statuses = std::cell::RefCell::new(vec![
            Some("working".to_string()),
            Some("working".to_string()),
            Some("done".to_string()),
        ]);
        let mut polls = 0u32;
        let ready = wait_for_agent_ready(
            60,
            Duration::from_millis(500),
            || {
                polls += 1;
                let mut v = statuses.borrow_mut();
                if v.is_empty() { Some("idle".to_string()) } else { v.remove(0) }
            },
            |_| {},
            || {
                clock += 500;
                clock
            },
        );
        assert_eq!(ready, ReadyOutcome::Ready);
        assert_eq!(polls, 3, "ready only when status reaches idle or done, not while working");
    }

    #[test]
    fn ready_wait_fails_fast_on_blocked_without_burning_the_ceiling() {
        // D3: a blocked pane ends the ready wait at once — the 60s ceiling
        // and its sleeps are never burned on a question nobody will answer.
        let mut clock = 0i64;
        let mut sleeps = 0u32;
        let ready = wait_for_agent_ready(
            60,
            Duration::from_millis(500),
            || Some("blocked".to_string()),
            |_| sleeps += 1,
            || {
                clock += 500;
                clock
            },
        );
        assert_eq!(ready, ReadyOutcome::Blocked);
        assert_eq!(sleeps, 0, "blocked is observed on the first check, before any sleep");
    }

    #[test]
    fn ready_wait_exhaustion_is_a_typed_spawn_failure_that_keeps_the_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        // 0-second ready-wait + an agent that never reports a status:
        // exhausted on the first check, before any sleep.
        opts.ready_wait_secs = 0;
        let mut fake = FakeHerdr::new();
        fake.status = RefCell::new(None);
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("ready-wait"), "{msg}"),
            other => panic!("expected SpawnFailed(ready-wait), got {other:?}"),
        }
        assert!(!result.closed_pane, "pane stays for inspection");
        assert!(fake.closed.borrow().is_empty());
        assert!(fake.prompt_calls.borrow().is_empty(), "no brief before readiness");
    }

    #[test]
    fn a_new_run_sends_the_brief_via_agent_prompt_and_start_argv_never_carries_it() {
        // herding-run-prompt-delivery D1: the live smoke proved a multi-line
        // brief cannot ride `agent start`'s argv (herdr
        // `invalid_agent_argument`); the brief travels via `agent prompt`.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        // start happened exactly once, addressed by job id — argv content is
        // agent_command tokens only by construction (the trait no longer
        // even accepts a prompt parameter).
        assert_eq!(fake.start_calls.borrow().as_slice(), ["job-1"]);
        // herding-brief-file D1: the agent receives a ONE-LINE pointer at
        // brief-1.txt; the brief body lives in the file.
        let prompts = fake.prompt_calls.borrow();
        assert_eq!(prompts.len(), 1, "exactly one pointer prompt for round 1");
        assert_eq!(prompts[0].0, "job-1");
        assert!(!prompts[0].1.contains('\n'), "pointer prompt is one line: {}", prompts[0].1);
        assert!(prompts[0].1.contains("brief-1.txt"), "pointer names the brief file: {}", prompts[0].1);
        let brief_text =
            std::fs::read_to_string(mailbox::brief_path(&bee_dir, &opts.job_id, 1)).unwrap();
        assert!(brief_text.contains("round 1"), "brief file names its round");
        assert!(brief_text.contains("result-1.json"), "brief file names the result file");
    }

    #[test]
    fn a_failed_brief_prompt_keeps_the_pane_as_forensics() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        fake.prompt_result = Err("send failed".to_string());
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                assert!(msg.contains("brief prompt failed"), "{msg}")
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
        // unlike a start failure, the agent is running: pane stays open.
        assert!(!result.closed_pane);
        assert!(fake.closed.borrow().is_empty());
    }

    #[test]
    fn a_valid_result_closes_the_pane_and_records_dispatch_and_ledger_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.status, MailboxStatus::Done),
            other => panic!("expected Result(done), got {other:?}"),
        }
        assert!(result.closed_pane);
        assert_eq!(fake.closed.borrow().as_slice(), ["w1:p2"]);

        let dispatch_log = std::fs::read_to_string(bee_dir.join("logs").join("dispatch.jsonl")).unwrap();
        assert!(dispatch_log.contains("\"job_id\":\"job-1\""), "{dispatch_log}");
        assert!(dispatch_log.contains("\"source\":\"herding-run\""), "{dispatch_log}");
        let ledger = std::fs::read_to_string(bee_dir.join("wave-ledger.jsonl")).unwrap();
        assert!(ledger.contains("\"wave_id\":\"job-1\""), "{ledger}");
        assert!(ledger.contains("\"pane_id\":\"w1:p2\""), "{ledger}");
    }

    #[test]
    fn a_blocked_result_is_still_valid_and_closes_the_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.status, MailboxStatus::Blocked),
            other => panic!("expected Result(blocked), got {other:?}"),
        }
        assert!(result.closed_pane, "a blocked-but-well-formed result is still a valid result (D6)");
    }

    // ─── StopAndAsk: options[] and leaning reach the orchestrator ────────

    /// The whole round trip in one probe: the worker's file is parsed and the
    /// values land in the JSON `--json` prints. Without this the orchestrator
    /// never receives the choice a worker offered (a2affcba).
    #[test]
    fn a_blocked_result_carries_its_options_and_leaning_into_the_emitted_json() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"blocked","summary":"two ways to do this","files_changed":[],"proof":"n/a","options":["Widen the cell to cover the parser too.","Split the parser into its own cell."],"leaning":"Split the parser into its own cell."}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);

        let envelope = result_envelope(&opts, &result, "herdr", None);
        let obj = envelope.as_object().expect("envelope is an object");
        assert_eq!(obj.get("outcome").and_then(Value::as_str), Some("blocked"));
        assert_eq!(
            obj.get("options"),
            Some(&serde_json::json!([
                "Widen the cell to cover the parser too.",
                "Split the parser into its own cell."
            ])),
            "options never reached the orchestrator: {envelope}"
        );
        assert_eq!(
            obj.get("leaning").and_then(Value::as_str),
            Some("Split the parser into its own cell."),
            "leaning never reached the orchestrator: {envelope}"
        );
        // done/blocked rides `outcome`; no `status` key was ever in this
        // envelope and StopAndAsk does not add one.
        assert!(obj.get("status").is_none(), "envelope grew a status key: {envelope}");
    }

    // ─── the carried dissent (slp-followup-gaps D3/D4/D5) ────────────────

    /// Seed one plain, unclaimed cell in the store the run resolves against.
    /// No claim file: `check_claim_ownership` reads "nobody owns it", which
    /// is the ordinary shape for a herded job whose cell the orchestrator
    /// already released.
    fn seed_cell(main_root: &Path, id: &str) {
        let dir = main_root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(format!("{id}.json")),
            serde_json::json!({
                "id": id,
                "feature": "demo",
                "role": "code",
                "title": "t",
                "status": "claimed",
                "trace": {"worker": "w-job-1"}
            })
            .to_string(),
        )
        .unwrap();
    }

    fn seeded_dissent_run(main_root: &Path, severity: &str, cell_id: Option<&str>) -> (Options, ExecResult) {
        let mut opts = test_options(main_root, false);
        opts.cell_id = cell_id.map(str::to_string);
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            format!(
                r#"{{"status":"blocked","summary":"the cell is wrong","files_changed":[],"proof":"n/a","dissent":{{"claim":"The paginator is not the bug.","alternative":"Fix the cursor encoder instead.","severity":"{severity}"}}}}"#
            ),
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        (opts, result)
    }

    fn carried_dissent(result: &ExecResult) -> &MailboxDissent {
        match &result.outcome {
            RunOutcome::Result(r) => r.dissent.as_ref().expect("the result carries a dissent"),
            other => panic!("expected a parsed result, got {other:?}"),
        }
    }

    #[test]
    fn a_carried_dissent_is_written_through_the_one_dissent_writer() {
        // D4: the control loop calls `record_dissent` itself, so the record
        // shape and the blocker tooth have exactly one implementation. The
        // proof is the cell file: a `blocker` dissent parks the cell.
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "demo-1");
        let (opts, result) = seeded_dissent_run(main_root, "blocker", Some("demo-1"));

        let transcript = transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), carried_dissent(&result));
        assert_eq!(transcript, DissentTranscript { recorded: true, error: None });

        let cell: Value = serde_json::from_str(
            &std::fs::read_to_string(main_root.join(".bee/cells/demo-1.json")).unwrap(),
        )
        .unwrap();
        let entry = cell.pointer("/trace/dissent/0").expect("the one writer appended the record");
        assert_eq!(entry.get("target").and_then(Value::as_str), Some("demo-1"));
        assert_eq!(entry.get("claim").and_then(Value::as_str), Some("The paginator is not the bug."));
        assert_eq!(
            entry.get("alternative").and_then(Value::as_str),
            Some("Fix the cursor encoder instead.")
        );
        assert_eq!(entry.get("severity").and_then(Value::as_str), Some("blocker"));
        assert_eq!(
            cell.get("status").and_then(Value::as_str),
            Some("blocked"),
            "the blocker tooth is the writer's, and it bit: {cell}"
        );

        let envelope = result_envelope(&opts, &result, "herdr", Some(&transcript));
        let obj = envelope.as_object().unwrap();
        assert_eq!(obj.get("dissent_recorded").and_then(Value::as_bool), Some(true), "{envelope}");
        assert!(obj.get("dissent_error").is_none(), "a green transcription names no error: {envelope}");
        assert_eq!(
            obj.get("dissent").and_then(|d| d.get("severity")).and_then(Value::as_str),
            Some("blocker"),
            "the raw dissent rides the envelope: {envelope}"
        );
    }

    #[test]
    fn a_dissent_with_no_cell_id_is_reported_and_never_swallowed() {
        // D5: no cell to record against is a LOUD failure — false plus a
        // reason — and the raw dissent still rides so it can be recorded by
        // hand.
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let (opts, result) = seeded_dissent_run(main_root, "consider", None);

        let transcript = transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), carried_dissent(&result));
        assert!(!transcript.recorded);
        let err = transcript.error.clone().expect("a failure always names its reason");
        assert!(err.contains("--cell-id"), "the reason must name the missing input: {err}");

        let envelope = result_envelope(&opts, &result, "herdr", Some(&transcript));
        let obj = envelope.as_object().unwrap();
        assert_eq!(obj.get("dissent_recorded").and_then(Value::as_bool), Some(false), "{envelope}");
        assert_eq!(obj.get("dissent_error").and_then(Value::as_str), Some(err.as_str()), "{envelope}");
        assert_eq!(
            obj.get("dissent"),
            Some(&serde_json::json!({
                "claim": "The paginator is not the bug.",
                "alternative": "Fix the cursor encoder instead.",
                "severity": "consider"
            })),
            "the raw dissent must survive a failed transcription: {envelope}"
        );
    }

    #[test]
    fn a_writer_refusal_rides_back_as_dissent_error_with_the_raw_dissent() {
        // D4: the parser passed `catastrophic` straight through, and the ONE
        // writer refused it by name. The refusal is reported, never hidden.
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "demo-1");
        let (opts, result) = seeded_dissent_run(main_root, "catastrophic", Some("demo-1"));

        let transcript = transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), carried_dissent(&result));
        assert!(!transcript.recorded);
        let err = transcript.error.clone().expect("a refusal always names its reason");
        assert!(err.contains("catastrophic"), "the writer's own refusal must ride back: {err}");

        let cell: Value = serde_json::from_str(
            &std::fs::read_to_string(main_root.join(".bee/cells/demo-1.json")).unwrap(),
        )
        .unwrap();
        assert!(cell.pointer("/trace/dissent").is_none(), "a refused dissent writes nothing: {cell}");
        assert_eq!(cell.get("status").and_then(Value::as_str), Some("claimed"));

        let envelope = result_envelope(&opts, &result, "herdr", Some(&transcript));
        let obj = envelope.as_object().unwrap();
        assert_eq!(obj.get("dissent_recorded").and_then(Value::as_bool), Some(false), "{envelope}");
        assert_eq!(obj.get("dissent_error").and_then(Value::as_str), Some(err.as_str()), "{envelope}");
        assert!(obj.get("dissent").is_some(), "the raw dissent must survive a refusal: {envelope}");
    }

    #[test]
    fn a_result_without_a_dissent_adds_no_dissent_key_at_all() {
        // The negative half of D3: today's exact key set, unchanged.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let dir = mailbox::mailbox_dir(&tmp.path().join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","options":["Do A."],"leaning":"Do A."}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);

        let envelope = result_envelope(&opts, &result, "herdr", None);
        let obj = envelope.as_object().unwrap();
        for key in ["dissent", "dissent_recorded", "dissent_error"] {
            assert!(obj.get(key).is_none(), "envelope grew {key} with no dissent carried: {envelope}");
        }
    }

    /// The negative half: a result carrying neither field emits the exact key
    /// set it emitted before StopAndAsk existed.
    #[test]
    fn a_result_without_options_emits_the_same_envelope_keys_as_before() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);

        let envelope = result_envelope(&opts, &result, "herdr", None);
        let obj = envelope.as_object().expect("envelope is an object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["closed_pane", "dry_run", "files_changed", "job_id", "outcome", "pane_id", "proof", "summary"],
            "envelope keys drifted for a result carrying neither field: {envelope}"
        );
    }

    #[test]
    fn seat_flag_writes_seat_into_the_result_envelope_and_absent_leaves_keys_identical() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.seat = Some("hat-risks".to_string());
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(envelope.get("seat").and_then(Value::as_str), Some("hat-risks"), "{envelope}");

        let mut keys: Vec<&str> = envelope.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["closed_pane", "dry_run", "files_changed", "job_id", "outcome", "pane_id", "proof", "seat", "summary"],
            "envelope keys drifted for a result with seat: {envelope}"
        );

        // Without seat, identical to before:
        opts.seat = None;
        let envelope_no_seat = result_envelope(&opts, &result, "herdr", None);
        assert!(envelope_no_seat.get("seat").is_none());
        let mut keys_no_seat: Vec<&str> = envelope_no_seat.as_object().unwrap().keys().map(String::as_str).collect();
        keys_no_seat.sort_unstable();
        assert_eq!(
            keys_no_seat,
            vec!["closed_pane", "dry_run", "files_changed", "job_id", "outcome", "pane_id", "proof", "summary"]
        );
    }

    // ─── the report rides the mailbox (pi-result-mailbox D1, D2) ────────
    //
    // The row above is this family's LEGACY row, unchanged and still exact:
    // a result with no `report_path` and no report file on disk emits the
    // same eight keys it emitted before this feature. The rows below are the
    // additive ones — each names the exact key set it expects, so a key
    // appearing unconditionally fails here rather than in a Pi session.

    /// Writes `report-N.md` into the job's mailbox and stamps its mtime
    /// `offset_secs` from now — the one knob the freshness rows turn.
    /// `execute` writes `brief-N.txt` while it runs, so a report seeded
    /// beforehand is otherwise always older than the round it belongs to.
    fn seed_report(main_root: &Path, job_id: &str, round: u32, offset_secs: i64) -> PathBuf {
        let bee_dir = main_root.join(".bee");
        std::fs::create_dir_all(mailbox::mailbox_dir(&bee_dir, job_id)).unwrap();
        let path = mailbox::report_path(&bee_dir, job_id, round);
        std::fs::write(&path, "# Report\n\nthe whole deliverable, far past one line\n").unwrap();
        let now = std::time::SystemTime::now();
        let at = if offset_secs >= 0 {
            now + Duration::from_secs(offset_secs as u64)
        } else {
            now - Duration::from_secs(offset_secs.unsigned_abs())
        };
        std::fs::OpenOptions::new().write(true).open(&path).unwrap().set_modified(at).unwrap();
        path
    }

    fn seed_result(main_root: &Path, job_id: &str, round: u32, body: &str) {
        let bee_dir = main_root.join(".bee");
        std::fs::create_dir_all(mailbox::mailbox_dir(&bee_dir, job_id)).unwrap();
        std::fs::write(mailbox::result_path(&bee_dir, job_id, round), body).unwrap();
    }

    fn envelope_keys(envelope: &Value) -> Vec<String> {
        let mut keys: Vec<String> = envelope.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    }

    #[test]
    fn a_fresh_convention_report_adds_report_path_and_nothing_else() {
        // D1's happy path: the worker never declared a path, the file is
        // where the brief told it to write one, and it is newer than the
        // round's own brief.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#,
        );
        let report = seed_report(tmp.path(), &opts.job_id, 1, 60);
        let result = execute(&opts, &FakeHerdr::new());

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(
            envelope.get("report_path").and_then(Value::as_str),
            Some(report.display().to_string().as_str()),
            "{envelope}"
        );
        assert_eq!(
            envelope_keys(&envelope),
            vec![
                "closed_pane",
                "dry_run",
                "files_changed",
                "job_id",
                "outcome",
                "pane_id",
                "proof",
                "report_path",
                "summary"
            ],
            "a report adds exactly one key: {envelope}"
        );
        assert!(
            !envelope.to_string().contains("the whole deliverable"),
            "the report BODY must never ride the envelope, at any size: {envelope}"
        );
    }

    #[test]
    fn a_declared_report_path_wins_over_the_convention_probe() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let declared = mailbox::mailbox_dir(&bee_dir, &opts.job_id).join("deliverable.md");
        seed_report(tmp.path(), &opts.job_id, 1, 60);
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":"deliverable.md"}"#,
        );
        std::fs::write(&declared, "# the one the worker named\n").unwrap();
        let result = execute(&opts, &FakeHerdr::new());

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(
            envelope.get("report_path").and_then(Value::as_str),
            Some(declared.display().to_string().as_str()),
            "the worker's own declaration must win over the convention guess: {envelope}"
        );
        assert!(envelope.get("report_note").is_none(), "{envelope}");
    }

    #[test]
    fn a_declared_report_path_that_is_not_there_becomes_a_note_never_a_guess() {
        // Advisor condition 3: expected-but-missing is said out loud. The
        // convention file sitting right beside it is NOT silently swapped in.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_report(tmp.path(), &opts.job_id, 1, 60);
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":"gone.md"}"#,
        );
        let result = execute(&opts, &FakeHerdr::new());

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert!(envelope.get("report_path").is_none(), "a missing file must not be attached: {envelope}");
        let note = envelope.get("report_note").and_then(Value::as_str).expect("a note names the gap");
        assert!(note.contains("gone.md"), "the note must name the declared path: {note}");
    }

    #[test]
    fn a_stale_same_round_report_becomes_a_note_never_a_silent_attach() {
        // The same-round resume case: the worker rewrote its result but left
        // the earlier attempt's report behind. Attaching it would hand the
        // orchestrator the wrong digest under the right name.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
        );
        seed_report(tmp.path(), &opts.job_id, 1, -3_600);
        let result = execute(&opts, &FakeHerdr::new());

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert!(envelope.get("report_path").is_none(), "a stale report must never attach: {envelope}");
        let note = envelope.get("report_note").and_then(Value::as_str).expect("a stale report is reported");
        assert!(note.contains("stale"), "the note must say why: {note}");
        assert!(note.contains("report-1.md"), "the note must name the file: {note}");
    }

    #[test]
    fn a_malformed_result_surfaces_the_error_and_the_report_together() {
        // A good report must never die with a broken result JSON.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_result(tmp.path(), &opts.job_id, 1, "{ not json at all");
        let report = seed_report(tmp.path(), &opts.job_id, 1, 60);
        let result = execute(&opts, &FakeHerdr::new());
        assert!(matches!(result.outcome, RunOutcome::Malformed { .. }), "got {:?}", result.outcome);

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert!(
            envelope.get("error").and_then(Value::as_str).is_some_and(|e| e.contains("not valid JSON")),
            "the error must survive: {envelope}"
        );
        assert_eq!(
            envelope.get("report_path").and_then(Value::as_str),
            Some(report.display().to_string().as_str()),
            "the report must survive beside it: {envelope}"
        );
    }

    #[test]
    fn a_malformed_result_with_no_report_keeps_the_error_only_key_set() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_result(tmp.path(), &opts.job_id, 1, "{ not json at all");
        let result = execute(&opts, &FakeHerdr::new());

        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(
            envelope_keys(&envelope),
            vec!["closed_pane", "dry_run", "error", "job_id", "outcome", "pane_id", "retryable"],
            "a malformed result with no report grew a key: {envelope}"
        );
    }

    // ─── retryable envelope bit (herding-cockpit-completeness D3) ────────

    #[test]
    fn envelope_has_retryable_true_on_spawn_failed() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let result = ExecResult {
            outcome: RunOutcome::SpawnFailed("failed to start".to_string()),
            pane_id: None,
            closed_pane: false,
        };
        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(
            envelope.get("retryable"),
            Some(&Value::Bool(true)),
            "spawn_failed must carry retryable: true: {envelope}"
        );
    }

    #[test]
    fn envelope_has_retryable_false_on_died_blocked_interrupted_cancelled_timed_out_idle() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let cases = vec![
            RunOutcome::Died { pid: Some(1234) },
            RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Blocked,
                summary: "blocked".to_string(),
                files_changed: vec![],
                proof: "n/a".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                report_path: None,
                report_note: None,
                question: None,
            })),
            RunOutcome::Interrupted,
            RunOutcome::Cancelled,
            RunOutcome::TimedOutIdle("idle timeout".to_string()),
        ];
        for outcome in cases {
            let label = outcome_label(&outcome);
            let result = ExecResult {
                outcome,
                pane_id: None,
                closed_pane: false,
            };
            let envelope = result_envelope(&opts, &result, "herdr", None);
            assert_eq!(
                envelope.get("retryable"),
                Some(&Value::Bool(false)),
                "{label} must carry retryable: false: {envelope}"
            );
        }
    }

    #[test]
    fn envelope_omits_retryable_on_done_and_dry_run() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let done_result = ExecResult {
            outcome: RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Done,
                summary: "done".to_string(),
                files_changed: vec![],
                proof: "green".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                report_path: None,
                report_note: None,
                question: None,
            })),
            pane_id: None,
            closed_pane: true,
        };
        let envelope = result_envelope(&opts, &done_result, "herdr", None);
        assert!(
            envelope.get("retryable").is_none(),
            "done envelope must not carry retryable: {envelope}"
        );

        let mut dry_run_opts = test_options(tmp.path(), true);
        dry_run_opts.dry_run = true;
        let dry_run_result = ExecResult {
            outcome: RunOutcome::DryRun("brief".to_string()),
            pane_id: None,
            closed_pane: false,
        };
        let dry_envelope = result_envelope(&dry_run_opts, &dry_run_result, "herdr", None);
        assert!(
            dry_envelope.get("retryable").is_none(),
            "dry_run envelope must not carry retryable: {dry_envelope}"
        );
    }

    // ─── the detach fact is a flag (pi-result-mailbox D6) ───────────────

    #[test]
    fn no_inbox_session_flag_writes_no_marker_at_all() {
        // D6 structurally: the sync path — this verb's own caller is waiting
        // on it — leaves nothing for any drain to deliver a second time.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
        );
        execute(&opts, &FakeHerdr::new());
        assert!(
            !tmp.path().join(".bee/result-inbox").exists(),
            "a run with no --inbox-session must write no marker"
        );
    }

    #[test]
    fn inbox_session_writes_the_marker_before_the_pane_is_split() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.inbox_session = Some("sess-7".to_string());
        opts.cell_id = Some("prm-1".to_string());
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
        );
        let marker = tmp.path().join(".bee/result-inbox/sess-7/job-1.json");
        let fake = FakeHerdr::new();
        *fake.probe_path.borrow_mut() = Some(marker.clone());
        execute(&opts, &fake);

        assert_eq!(
            *fake.probe_seen.borrow(),
            Some(true),
            "the marker must already exist when the pane is split — a result cannot beat its own marker"
        );
        let m: Value = serde_json::from_str(&std::fs::read_to_string(&marker).unwrap()).unwrap();
        assert_eq!(m.get("job_id").and_then(Value::as_str), Some("job-1"), "{m}");
        assert_eq!(m.get("cell_id").and_then(Value::as_str), Some("prm-1"), "{m}");
        assert_eq!(
            m.get("mailbox").and_then(Value::as_str),
            Some(mailbox::mailbox_dir(&tmp.path().join(".bee"), "job-1").display().to_string().as_str()),
            "{m}"
        );
        assert!(m.get("summary").is_none(), "the marker points at the mailbox, it never copies it: {m}");
    }

    #[test]
    fn an_unusable_inbox_session_token_writes_no_marker_and_walks_nowhere() {
        for token in ["", "   ", "..", "../elsewhere", "a/b"] {
            let tmp = tempfile::tempdir().unwrap();
            let mut opts = test_options(tmp.path(), false);
            opts.inbox_session = Some(token.to_string());
            seed_result(
                tmp.path(),
                &opts.job_id,
                1,
                r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
            );
            execute(&opts, &FakeHerdr::new());
            assert!(
                !tmp.path().join(".bee/result-inbox").exists(),
                "token {token:?} wrote a marker anyway"
            );
            assert!(!tmp.path().join("elsewhere").exists(), "token {token:?} escaped the inbox root");
        }
    }

    #[test]
    fn a_dry_run_with_an_inbox_session_promises_no_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), true);
        opts.inbox_session = Some("sess-7".to_string());
        let result = execute(&opts, &PanicHerdr);
        assert!(matches!(result.outcome, RunOutcome::DryRun(_)), "got {:?}", result.outcome);
        assert!(
            !tmp.path().join(".bee/result-inbox").exists(),
            "a dry run spawns nothing, so it must leave no pending marker"
        );
    }

    #[test]
    fn parse_options_reads_the_inbox_session_flag_and_defaults_to_none() {
        let with = parse_options(&["--task", "t", "--main-root", ".", "--inbox-session", "sess-7"]).unwrap();
        assert_eq!(with.inbox_session.as_deref(), Some("sess-7"));
        let without = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
        assert_eq!(without.inbox_session, None);
    }

    #[test]
    fn parse_options_reads_the_seat_flag_and_defaults_to_none() {
        let with = parse_options(&["--task", "t", "--main-root", ".", "--seat", "hat-risks"]).unwrap();
        assert_eq!(with.seat.as_deref(), Some("hat-risks"));
        let without = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
        assert_eq!(without.seat, None);
    }

    #[test]
    fn seat_flag_writes_seat_into_the_inbox_marker_and_absent_leaves_it_out() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.inbox_session = Some("sess-7".to_string());
        opts.seat = Some("hat-risks".to_string());
        seed_result(
            tmp.path(),
            &opts.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
        );
        let marker = tmp.path().join(".bee/result-inbox/sess-7/job-1.json");
        execute(&opts, &FakeHerdr::new());

        let m: Value = serde_json::from_str(&std::fs::read_to_string(&marker).unwrap()).unwrap();
        assert_eq!(m.get("job_id").and_then(Value::as_str), Some("job-1"), "{m}");
        assert_eq!(m.get("seat").and_then(Value::as_str), Some("hat-risks"), "{m}");

        let tmp2 = tempfile::tempdir().unwrap();
        let mut opts2 = test_options(tmp2.path(), false);
        opts2.inbox_session = Some("sess-7".to_string());
        opts2.seat = None;
        seed_result(
            tmp2.path(),
            &opts2.job_id,
            1,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p"}"#,
        );
        let marker2 = tmp2.path().join(".bee/result-inbox/sess-7/job-1.json");
        execute(&opts2, &FakeHerdr::new());

        let m2: Value = serde_json::from_str(&std::fs::read_to_string(&marker2).unwrap()).unwrap();
        assert_eq!(m2.get("job_id").and_then(Value::as_str), Some("job-1"), "{m2}");
        assert!(m2.get("seat").is_none(), "absent seat must not appear in marker: {m2}");
    }

    #[test]
    fn timeout_keeps_the_pane_open_unless_close_always() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1; // no heartbeat ever arrives; trips fast
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::TimedOutIdle(_)), "got {:?}", result.outcome);
        assert!(!result.closed_pane);
        assert!(fake.closed.borrow().is_empty());
    }

    #[test]
    fn close_always_closes_the_pane_even_on_a_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1;
        opts.close_always = true;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::TimedOutIdle(_)), "got {:?}", result.outcome);
        assert!(result.closed_pane);
        assert_eq!(fake.closed.borrow().as_slice(), ["w1:p2"]);
    }

    #[test]
    fn stale_heartbeat_with_matching_pane_text_pauses_limit_keeps_pane_even_with_close_always_and_stamps_job_json() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1;
        opts.close_always = true;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("You've hit your session limit · resets 6:20pm (Asia/Bangkok)\n".to_string());
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::PausedLimit), "got {:?}", result.outcome);
        assert!(!result.closed_pane, "pane must NOT be closed even with close_always");
        assert!(fake.closed.borrow().is_empty(), "pane must remain open in herdr");

        let job_file_path = mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id);
        let job: Value = serde_json::from_str(&std::fs::read_to_string(job_file_path).unwrap()).unwrap();
        assert_eq!(job["limit_reset_hint"], "You've hit your session limit · resets 6:20pm (Asia/Bangkok)");
        assert!(job.get("paused_limit_at").is_some());
    }

    #[test]
    fn stale_heartbeat_with_non_matching_pane_text_times_out_idle_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1;
        opts.close_always = true;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("waiting for something else...".to_string());
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::TimedOutIdle(_)), "got {:?}", result.outcome);
        assert!(result.closed_pane, "TimedOutIdle closes with close_always");
        assert_eq!(fake.closed.borrow().as_slice(), ["w1:p2"]);
    }

    #[test]
    fn fresh_heartbeat_with_matching_pane_text_keeps_waiting_until_result_ready() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("hit your session limit (in discussion only)".to_string());
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert!(fake.pane_read_calls.borrow().is_empty(), "pane_read must not be called when result is ready with fresh heartbeat");
    }

    #[test]
    fn pane_read_is_not_called_while_heartbeat_is_fresh_and_polled_when_stale() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("regular error output".to_string());
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::TimedOutIdle(_)), "got {:?}", result.outcome);
        // Across the fresh-heartbeat ticks before staleness, pane_read was never called.
        // Once heartbeat went stale, pane_read was called once to check for limit patterns,
        // then once more by `diagnose_giveup` (hps-7) on the way out of the give-up path.
        let reads = fake.pane_read_calls.borrow();
        assert_eq!(reads.len(), 2, "pane_read should be called once for the limit check and once for hps-7's diagnosis, never on fresh ticks: {:?}", *reads);
        assert_eq!(reads[0], "w1:p2");
        assert_eq!(reads[1], "w1:p2");
    }

    // ─── hps-7: diagnosis wired into the three give-up paths (D5) ───────

    #[test]
    fn diagnose_giveup_upgrades_the_generic_message_on_a_match() {
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        let msg = diagnose_giveup(&fake, "job-1", "w1:p2", "generic timeout text".to_string());
        assert!(msg.contains("generic timeout text"), "generic prefix dropped: {msg}");
        assert!(msg.contains("w1:p2"), "pane id missing: {msg}");
        assert!(msg.contains("job-1"), "job id missing: {msg}");
        assert!(msg.contains("Trust this folder?"), "matched line not quoted: {msg}");
        assert!(msg.contains("remedy"), "remedy missing: {msg}");
        assert!(msg.contains("pane tail:"), "pane tail missing: {msg}");
    }

    #[test]
    fn diagnose_giveup_carries_the_pane_tail_on_a_clipped_narrow_pane_capture() {
        // The live acceptance probe's exact shape: an eight-column clipped
        // pane leaves only a short arrow-key nav footer for
        // `find_prompt_diagnosis` to match — nothing in that fragment names
        // the workspace-trust dialog above it. The pane tail must carry
        // that context, or the give-up message stays as unreadable as the
        // bare matched line.
        let clipped_pane = "Trust th\nis works\npace\n\n↑/↓ Na\n";
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some(clipped_pane.to_string());
        let msg = diagnose_giveup(&fake, "job-1", "w1:p2", "generic timeout text".to_string());
        assert!(msg.contains("\"↑/↓ Na\""), "matched line not quoted: {msg}");
        assert!(msg.contains("pane tail:"), "pane tail missing: {msg}");
        assert!(msg.contains("Trust th"), "clipped trust-dialog line dropped from tail: {msg}");
    }

    #[test]
    fn diagnose_giveup_leaves_the_generic_message_byte_for_byte_on_no_match() {
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("compiling…\nall green\n".to_string());
        let generic = "generic timeout text".to_string();
        let msg = diagnose_giveup(&fake, "job-1", "w1:p2", generic.clone());
        assert!(msg.starts_with(&generic), "generic text dropped: {msg}");
        assert!(msg.contains("pane tail:"), "pane tail label missing: {msg}");
        assert!(msg.contains("all green"), "pane content missing from tail: {msg}");
    }

    #[test]
    fn spawn_failed_remedy_formats_inspect_unclaim_and_release() {
        let msg = spawn_failed_remedy(Some("hrc-3"), Some("w-hrc-3"), Some("w5:pS"));
        assert_eq!(
            msg,
            "inspect pane w5:pS (herdr pane read w5:pS); unwind: bee cells unclaim --id hrc-3; bee reservations release --agent w-hrc-3 --cell hrc-3"
        );
    }

    #[test]
    fn spawn_failed_remedy_without_cell_id_reports_no_cell_id_given() {
        let msg = spawn_failed_remedy(None, Some("w-hrc-3"), Some("w5:pS"));
        assert_eq!(
            msg,
            "inspect pane w5:pS (herdr pane read w5:pS); unwind: no --cell-id was given, release any claim you took by hand"
        );
    }

    #[test]
    fn spawn_failed_remedy_without_pane_id_omits_inspect_prefix() {
        let msg = spawn_failed_remedy(Some("hrc-3"), Some("w-hrc-3"), None);
        assert_eq!(
            msg,
            "unwind: bee cells unclaim --id hrc-3; bee reservations release --agent w-hrc-3 --cell hrc-3"
        );
    }

    #[test]
    fn spawn_failed_remedy_without_agent_omits_agent_flag() {
        let msg = spawn_failed_remedy(Some("hrc-3"), None, Some("w5:pS"));
        assert_eq!(
            msg,
            "inspect pane w5:pS (herdr pane read w5:pS); unwind: bee cells unclaim --id hrc-3; bee reservations release --cell hrc-3"
        );
    }

    #[test]
    fn spawn_failed_remedy_with_all_none_fields() {
        let msg = spawn_failed_remedy(None, None, None);
        assert_eq!(msg, "unwind: no --cell-id was given, release any claim you took by hand");
    }

    #[test]
    fn diagnose_giveup_leaves_the_generic_message_byte_for_byte_on_a_failing_pane_read() {
        let fake = FakeHerdr::new();
        // Even a pane whose text WOULD match if it could be read must never
        // change which message comes back once `pane_read` itself fails.
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        *fake.pane_read_err.borrow_mut() = Some("herdr: pane gone".to_string());
        let generic = "generic timeout text".to_string();
        let msg = diagnose_giveup(&fake, "job-1", "w1:p2", generic.clone());
        assert_eq!(msg, generic, "a pane_read failure must not change which error is returned");
    }

    #[test]
    fn ready_gate_timeout_names_the_question_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.ready_wait_secs = 0; // exhausted on the first check, no sleep
        let fake = FakeHerdr::new();
        *fake.status.borrow_mut() = Some("working".to_string()); // never idle/done/blocked
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                assert!(msg.contains("ready-wait"), "generic ready-wait text dropped: {msg}");
                assert!(msg.contains("Trust this folder?"), "question not named: {msg}");
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    #[test]
    fn ready_gate_blocked_still_wins_over_a_diagnosis_match_in_the_same_pane_text() {
        // D3's fast path is untouched by hps-7: `blocked` is checked first
        // and produces `blocked_message`, never the diagnosis pass, even
        // when the pane text would also match `find_prompt_diagnosis`.
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeHerdr::new();
        *fake.status.borrow_mut() = Some("blocked".to_string());
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                assert!(msg.contains("is blocked"), "expected D3's blocked_message shape, got: {msg}");
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    #[test]
    fn round_poll_idle_timeout_names_the_question_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 1;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::TimedOutIdle(msg) => {
                assert!(msg.contains("idle timeout"), "generic idle-timeout text dropped: {msg}");
                assert!(msg.contains("Trust this folder?"), "question not named: {msg}");
            }
            other => panic!("expected TimedOutIdle, got {other:?}"),
        }
    }

    #[test]
    fn delivery_never_acked_names_the_question_on_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeHerdr::new();
        // idle/done with no ack ever written: `deliver_pointer` resends
        // until `DELIVERY_RESEND_ATTEMPTS` is exhausted (NeverAcked's
        // ResendAttempts bound).
        *fake.status.borrow_mut() = Some("idle".to_string());
        *fake.pane_text.borrow_mut() = Some("Trust this folder?\n".to_string());
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                assert!(msg.contains("brief prompt failed after start"), "generic delivery text dropped: {msg}");
                assert!(msg.contains("Trust this folder?"), "question not named: {msg}");
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    // ─── flag parsing ───────────────────────────────────────────────────

    #[test]
    fn parse_options_requires_task_or_task_file() {
        let err = parse_options(&["--main-root", "."]).unwrap_err();
        assert!(err.contains("--task"), "{err}");
    }

    #[test]
    fn parse_options_reads_task_from_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let task_file = tmp.path().join("task.txt");
        std::fs::write(&task_file, "fix the thing\n").unwrap();
        let opts = parse_options(&["--task-file", task_file.to_str().unwrap(), "--main-root", "."]).unwrap();
        assert_eq!(opts.task, "fix the thing");
    }

    #[test]
    fn resolve_task_file_dash_reads_the_brief_from_stdin() {
        let task = resolve_task_with_stdin(None, Some("-"), || "the full brief\n".to_string()).unwrap();
        assert_eq!(task, "the full brief");
    }

    #[test]
    fn resolve_task_file_dash_ignores_an_explicit_task_flag_first() {
        // `--task` still wins over `--task-file -` when both are given —
        // the stdin read never fires (proven by a fake that panics).
        let task = resolve_task_with_stdin(Some("inline task"), Some("-"), || {
            panic!("stdin should not be read when --task is given")
        })
        .unwrap();
        assert_eq!(task, "inline task");
    }

    #[test]
    fn resolve_task_file_path_behavior_is_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let task_file = tmp.path().join("task.txt");
        std::fs::write(&task_file, "fix the thing\n").unwrap();
        let task = resolve_task_with_stdin(None, Some(task_file.to_str().unwrap()), || {
            panic!("stdin should not be read for an ordinary file path")
        })
        .unwrap();
        assert_eq!(task, "fix the thing");
    }

    #[test]
    fn resolve_task_file_dash_with_empty_stdin_refuses_like_an_empty_task() {
        let err = resolve_task_with_stdin(None, Some("-"), || String::new()).unwrap_err();
        assert_eq!(err, "--task or --task-file is required");
    }

    #[test]
    fn resolve_task_file_dash_with_whitespace_only_stdin_refuses() {
        let err = resolve_task_with_stdin(None, Some("-"), || "\n\n".to_string()).unwrap_err();
        assert_eq!(err, "--task or --task-file is required");
    }

    #[test]
    fn parse_options_applies_close_always_json_and_dry_run_flags() {
        let opts = parse_options(&[
            "--task",
            "x",
            "--main-root",
            ".",
            "--close-always",
            "--json",
            "--dry-run",
            "--idle-timeout",
            "30",
            "--ceiling",
            "60",
        ])
        .unwrap();
        assert!(opts.close_always);
        assert!(opts.json);
        assert!(opts.dry_run);
        assert_eq!(opts.idle_timeout_secs, 30);
        assert_eq!(opts.ceiling_secs, 60);
    }

    #[test]
    fn parse_options_continue_sets_is_continue_and_the_job_id() {
        let opts = parse_options(&["--task", "round 2", "--main-root", ".", "--continue", "job-9"]).unwrap();
        assert!(opts.is_continue);
        assert_eq!(opts.job_id, "job-9");
    }

    #[test]
    fn parse_options_reads_the_agent_flag() {
        let opts =
            parse_options(&["--task", "x", "--main-root", ".", "--agent", "codex-herd"]).unwrap();
        assert_eq!(opts.agent.as_deref(), Some("codex-herd"));
    }

    #[test]
    fn parse_options_agent_defaults_to_none() {
        let opts = parse_options(&["--task", "x", "--main-root", "."]).unwrap();
        assert_eq!(opts.agent, None);
    }

    #[test]
    fn parse_options_continue_still_parses_agent_but_execute_continue_never_reads_it() {
        // herd-registry D2: `--continue` ignores `--agent` because the pane
        // already exists — proven below by `execute_continue` running to
        // completion with `opts.agent` set and never needing to resolve an
        // agent command at all (a fake `PaneTransport` with no `agent_start` wiring
        // would panic if it were ever called on this path).
        let opts = parse_options(&[
            "--task",
            "round 2",
            "--main-root",
            ".",
            "--continue",
            "job-9",
            "--agent",
            "codex-herd",
        ])
        .unwrap();
        assert!(opts.is_continue);
        assert_eq!(opts.agent.as_deref(), Some("codex-herd"));
    }

    #[test]
    fn a_spawn_resolves_the_named_agent_through_the_registry_over_agent_command() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agent_command": ["claude", "--model", "sonnet"],
                    "agents": {"codex-herd": ["codex", "--flag"]}
                }
            })
            .to_string(),
        )
        .unwrap();
        let mut opts = test_options(main_root, false);
        opts.agent = Some("codex-herd".to_string());
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(fake.started_kind.borrow().as_deref(), Some("codex"));
    }

    #[test]
    fn a_spawn_with_an_unknown_agent_name_refuses_typed_listing_registry_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({"herding": {"agents": {"codex-herd": ["codex", "--flag"]}}}).to_string(),
        )
        .unwrap();
        let mut opts = test_options(main_root, false);
        opts.agent = Some("no-such-herd".to_string());
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::SpawnFailed(msg) => {
                assert!(msg.contains("codex-herd"), "{msg}");
            }
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    // ─── D3/D4: built-in registry defaults + per-agent env ─────────────

    fn seeded_result_dir(bee_dir: &Path, job_id: &str) {
        let dir = mailbox::mailbox_dir(bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
    }

    #[test]
    fn built_in_agents_resolve_and_spawn_with_zero_herding_config() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        // No config.json at all — resolve_agent_command's cfg falls back
        // to Value::Null, and the registry still seeds the built-ins.
        let mut opts = test_options(main_root, false);
        opts.agent = Some("agy-flash".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(fake.started_kind.borrow().as_deref(), Some("agy"));
        assert_eq!(fake.started_args.borrow().as_deref(), Some(&["--dangerously-skip-permissions".to_string()][..]));
    }

    #[test]
    fn a_same_name_config_entry_overrides_the_built_in_agents_argv() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({"herding": {"agents": {"agy-flash": ["agy", "--custom-flag"]}}}).to_string(),
        )
        .unwrap();
        let mut opts = test_options(main_root, false);
        opts.agent = Some("agy-flash".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(fake.started_kind.borrow().as_deref(), Some("agy"));
        assert_eq!(fake.started_args.borrow().as_deref(), Some(&["--custom-flag".to_string()][..]));
    }

    #[test]
    fn an_object_shape_registry_entry_carries_env_into_the_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "codex-envd": {
                            "argv": ["codex", "--flag"],
                            "env": {"API_KEY": "it's-a-secret"},
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        let mut opts = test_options(main_root, false);
        opts.agent = Some("codex-envd".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        let calls = fake.pane_run_calls.borrow();
        assert_eq!(calls.len(), 1, "exactly one env export line must be sent, got {calls:?}");
        assert_eq!(calls[0].0, "w1:p2", "the export line must go to the newly split pane");
        assert_eq!(
            calls[0].1,
            r#"export API_KEY='it'\''s-a-secret' BEE_HERDING_JOB_ID='job-1' BEE_HERDING_WORKER='1'"#
        );
    }

    #[test]
    fn a_bad_env_key_drops_the_whole_entry_and_the_spawn_refuses_typed() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "codex-badkey": {"argv": ["codex"], "env": {"1BAD": "v"}},
                        "codex-badval": {"argv": ["codex"], "env": {"OK": "line1\nline2"}},
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        for bad in ["codex-badkey", "codex-badval"] {
            let mut opts = test_options(main_root, false);
            opts.agent = Some(bad.to_string());
            let fake = FakeHerdr::new();
            let result = execute(&opts, &fake);
            match &result.outcome {
                RunOutcome::SpawnFailed(msg) => assert!(msg.contains(bad), "{msg}"),
                other => panic!("expected SpawnFailed for {bad}, got {other:?}"),
            }
            assert!(fake.pane_run_calls.borrow().is_empty(), "a dropped entry must never reach pane_run");
            assert!(fake.start_calls.borrow().is_empty(), "a dropped entry must never reach agent_start");
        }
    }

    #[test]
    fn the_export_line_is_always_sent_before_agent_start_marker_present_even_for_array_shape_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "codex-envd": {"argv": ["codex", "--flag"], "env": {"K": "v"}},
                        "codex-plain": ["codex", "--flag"],
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut opts = test_options(main_root, false);
        opts.agent = Some("codex-envd".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        let log = fake.call_log.borrow();
        let pane_run_idx = log.iter().position(|c| *c == "pane_run").expect("pane_run must be called");
        let agent_start_idx = log.iter().position(|c| *c == "agent_start").expect("agent_start must be called");
        assert!(pane_run_idx < agent_start_idx, "pane_run must precede agent_start: {log:?}");
        assert_eq!(
            fake.pane_run_calls.borrow()[0].1,
            "export BEE_HERDING_JOB_ID='job-1' BEE_HERDING_WORKER='1' K='v'"
        );

        // herding-worker-standalone D2: a fresh spawn ALWAYS sends the
        // export, marker included, even for an array-shape (env-less)
        // registry entry.
        let mut opts2 = test_options(main_root, false);
        opts2.agent = Some("codex-plain".to_string());
        opts2.job_id = "job-plain".to_string();
        seeded_result_dir(&main_root.join(".bee"), &opts2.job_id);
        let fake2 = FakeHerdr::new();
        let result2 = execute(&opts2, &fake2);
        assert!(matches!(result2.outcome, RunOutcome::Result(_)), "got {:?}", result2.outcome);
        let calls2 = fake2.pane_run_calls.borrow();
        assert_eq!(calls2.len(), 1, "an array-shape entry must still send the marker export, got {calls2:?}");
        assert_eq!(calls2[0].1, "export BEE_HERDING_JOB_ID='job-plain' BEE_HERDING_WORKER='1'");
    }

    #[test]
    fn pane_env_passthrough_exports_dispatch_permit_and_session_alongside_markers() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "codex-plain": ["codex", "--flag"],
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut opts = test_options(main_root, false);
        opts.agent = Some("codex-plain".to_string());
        opts.pane_env_passthrough.insert("BEE_DISPATCH_ID".to_string(), "disp-1".to_string());
        opts.pane_env_passthrough.insert("BEE_RELEASE_VERSION".to_string(), "2.38.0".to_string());
        opts.pane_env_passthrough.insert("BEE_SESSION_ID".to_string(), "sess-1".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        let calls = fake.pane_run_calls.borrow();
        assert_eq!(calls.len(), 1, "an export line must be sent, got {calls:?}");
        assert_eq!(
            calls[0].1,
            "export BEE_DISPATCH_ID='disp-1' BEE_HERDING_JOB_ID='job-1' BEE_HERDING_WORKER='1' BEE_RELEASE_VERSION='2.38.0' BEE_SESSION_ID='sess-1'"
        );
    }

    #[test]
    fn resolve_pane_env_passthrough_selection_rules() {
        // with BEE_DISPATCH_ID set it selects the three non-empty vars
        let selected = resolve_pane_env_passthrough_from(|k| match k {
            "BEE_DISPATCH_ID" => Some("disp-1".into()),
            "BEE_RELEASE_VERSION" => Some("2.38.0".into()),
            "BEE_SESSION_ID" => Some("sess-1".into()),
            _ => None,
        });
        assert_eq!(selected.get("BEE_DISPATCH_ID").map(String::as_str), Some("disp-1"));
        assert_eq!(selected.get("BEE_RELEASE_VERSION").map(String::as_str), Some("2.38.0"));
        assert_eq!(selected.get("BEE_SESSION_ID").map(String::as_str), Some("sess-1"));
        assert_eq!(selected.len(), 3);

        // empty values for optional passthroughs are skipped when dispatch id is set
        let partial = resolve_pane_env_passthrough_from(|k| match k {
            "BEE_DISPATCH_ID" => Some("disp-1".into()),
            "BEE_RELEASE_VERSION" => Some("  ".into()),
            "BEE_SESSION_ID" => Some("sess-1".into()),
            _ => None,
        });
        assert_eq!(partial.get("BEE_DISPATCH_ID").map(String::as_str), Some("disp-1"));
        assert!(!partial.contains_key("BEE_RELEASE_VERSION"));
        assert_eq!(partial.get("BEE_SESSION_ID").map(String::as_str), Some("sess-1"));
        assert_eq!(partial.len(), 2);

        // without BEE_DISPATCH_ID it selects nothing even when BEE_SESSION_ID is set
        let without_disp = resolve_pane_env_passthrough_from(|k| match k {
            "BEE_SESSION_ID" => Some("sess-1".into()),
            "BEE_RELEASE_VERSION" => Some("2.38.0".into()),
            _ => None,
        });
        assert!(without_disp.is_empty(), "must select nothing when BEE_DISPATCH_ID is absent");

        // empty/whitespace BEE_DISPATCH_ID also selects nothing
        let empty_disp = resolve_pane_env_passthrough_from(|k| match k {
            "BEE_DISPATCH_ID" => Some("   ".into()),
            "BEE_SESSION_ID" => Some("sess-1".into()),
            _ => None,
        });
        assert!(empty_disp.is_empty(), "must select nothing when BEE_DISPATCH_ID is empty");
    }

    // ─── hps-8 (D5): workspace-trust pre-flight ─────────────────────────

    #[test]
    fn preflight_appends_the_cwd_when_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let trust_file = tmp.path().join("settings.json");
        std::fs::write(&trust_file, r#"{"trustedWorkspaces": ["/already/trusted"], "other": "kept"}"#).unwrap();
        let trust = WorkspaceTrust { file: trust_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        let cwd = Path::new("/some/fresh/worktree");

        let outcome = preflight_workspace_trust(&trust, cwd);
        assert_eq!(outcome, TrustPreflightOutcome::Appended);

        let written: Value = serde_json::from_str(&std::fs::read_to_string(&trust_file).unwrap()).unwrap();
        let arr = written["trustedWorkspaces"].as_array().unwrap();
        assert!(arr.iter().any(|v| v.as_str() == Some("/already/trusted")));
        assert!(arr.iter().any(|v| v.as_str() == Some("/some/fresh/worktree")));
        assert_eq!(written["other"], "kept", "fields outside the named array must survive untouched");
    }

    #[test]
    fn preflight_leaves_an_already_present_path_untouched_no_rewrite() {
        let tmp = tempfile::tempdir().unwrap();
        let trust_file = tmp.path().join("settings.json");
        let original = r#"{"trustedWorkspaces": ["/some/fresh/worktree"]}"#;
        std::fs::write(&trust_file, original).unwrap();
        let trust = WorkspaceTrust { file: trust_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        let cwd = Path::new("/some/fresh/worktree");

        let outcome = preflight_workspace_trust(&trust, cwd);
        assert_eq!(outcome, TrustPreflightOutcome::AlreadyTrusted);
        assert_eq!(std::fs::read_to_string(&trust_file).unwrap(), original, "no rewrite when cwd is already present");
    }

    #[test]
    fn preflight_warns_and_proceeds_on_a_missing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let trust_file = tmp.path().join("does-not-exist.json");
        let trust = WorkspaceTrust { file: trust_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        let outcome = preflight_workspace_trust(&trust, Path::new("/cwd"));
        assert!(matches!(outcome, TrustPreflightOutcome::Warning(_)), "got {outcome:?}");
    }

    #[test]
    fn preflight_warns_and_proceeds_on_unparsable_json() {
        let tmp = tempfile::tempdir().unwrap();
        let trust_file = tmp.path().join("settings.json");
        std::fs::write(&trust_file, "not json at all").unwrap();
        let trust = WorkspaceTrust { file: trust_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        let outcome = preflight_workspace_trust(&trust, Path::new("/cwd"));
        assert!(matches!(outcome, TrustPreflightOutcome::Warning(_)), "got {outcome:?}");
    }

    #[test]
    fn preflight_warns_and_proceeds_on_a_missing_or_non_array_key() {
        let tmp = tempfile::tempdir().unwrap();
        let missing_key_file = tmp.path().join("missing-key.json");
        std::fs::write(&missing_key_file, r#"{"other": "field"}"#).unwrap();
        let trust =
            WorkspaceTrust { file: missing_key_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        assert!(matches!(preflight_workspace_trust(&trust, Path::new("/cwd")), TrustPreflightOutcome::Warning(_)));

        let non_array_file = tmp.path().join("non-array.json");
        std::fs::write(&non_array_file, r#"{"trustedWorkspaces": "not-an-array"}"#).unwrap();
        let trust =
            WorkspaceTrust { file: non_array_file.display().to_string(), key: "trustedWorkspaces".to_string() };
        assert!(matches!(preflight_workspace_trust(&trust, Path::new("/cwd")), TrustPreflightOutcome::Warning(_)));
    }

    #[cfg(unix)]
    #[test]
    fn preflight_warns_and_proceeds_when_the_file_is_unwritable() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        // A read-only DIRECTORY, not just a read-only file, so the atomic
        // write's tmp-then-rename (which needs to create a file in the
        // parent dir) fails regardless of the target file's own mode.
        let trust_file = tmp.path().join("settings.json");
        std::fs::write(&trust_file, r#"{"trustedWorkspaces": []}"#).unwrap();
        std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        let trust = WorkspaceTrust { file: trust_file.display().to_string(), key: "trustedWorkspaces".to_string() };

        let outcome = preflight_workspace_trust(&trust, Path::new("/cwd"));

        // Restore write permission so tempdir cleanup can remove the file.
        std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(matches!(outcome, TrustPreflightOutcome::Warning(_)), "got {outcome:?}");
    }

    #[test]
    fn a_fresh_spawn_pre_flights_workspace_trust_before_the_pane_split() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        let trust_file = main_root.join("antigravity-settings.json");
        std::fs::write(&trust_file, r#"{"trustedWorkspaces": []}"#).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "agy-flash": {
                            "argv": ["agy", "--dangerously-skip-permissions"],
                            "workspace_trust": {
                                "file": trust_file.display().to_string(),
                                "key": "trustedWorkspaces",
                            },
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut opts = test_options(main_root, false);
        opts.agent = Some("agy-flash".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);

        let written: Value = serde_json::from_str(&std::fs::read_to_string(&trust_file).unwrap()).unwrap();
        let arr = written["trustedWorkspaces"].as_array().unwrap();
        assert!(
            arr.iter().any(|v| v.as_str() == Some(opts.cwd.display().to_string().as_str())),
            "the run's cwd must be appended to the trust store, got {written}"
        );
    }

    #[test]
    fn a_fresh_spawn_proceeds_when_the_workspace_trust_file_is_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "agy-flash": {
                            "argv": ["agy", "--dangerously-skip-permissions"],
                            "workspace_trust": {
                                "file": main_root.join("no-such-file.json").display().to_string(),
                                "key": "trustedWorkspaces",
                            },
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut opts = test_options(main_root, false);
        opts.agent = Some("agy-flash".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(
            matches!(result.outcome, RunOutcome::Result(_)),
            "a missing trust file must never fail the run, got {:?}",
            result.outcome
        );
    }

    #[test]
    fn the_marker_wins_over_a_same_name_per_agent_env_value() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        std::fs::create_dir_all(main_root.join(".bee")).unwrap();
        std::fs::write(
            main_root.join(".bee/config.json"),
            serde_json::json!({
                "herding": {
                    "agents": {
                        "codex-override": {
                            "argv": ["codex", "--flag"],
                            "env": {"BEE_HERDING_WORKER": "0"},
                        }
                    }
                }
            })
            .to_string(),
        )
        .unwrap();

        let mut opts = test_options(main_root, false);
        opts.agent = Some("codex-override".to_string());
        seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        let calls = fake.pane_run_calls.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(
            calls[0].1,
            "export BEE_HERDING_JOB_ID='job-1' BEE_HERDING_WORKER='1'",
            "the marker must win over a same-name per-agent value"
        );
    }

    // ─── --continue (D3) ────────────────────────────────────────────────

    #[test]
    fn continue_sends_a_prompt_to_the_recorded_pane_and_never_calls_agent_start() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        // Round 2's ack is seeded up front, distinct from round 2's result
        // below — delivery (the ack) and completion (the result) are
        // separate concerns (herding-prompt-stall D4); the result still
        // lands later from the background writer thread, unaffected.
        seed_ack(tmp.path(), "job-1", 2);
        let opts = continue_options(tmp.path(), false);
        let fake = FakeHerdr::new();

        // Round 2's result lands from a second thread shortly after the
        // wait starts — NOT before `execute` is called, which would let
        // the directory listing see it as round 2 already being the
        // "prior" round and ask for round 3 instead. `execute_continue`
        // sends its prompt (and writes the updated job.json) before the
        // wait loop starts, so this thread racing the write is safe: the
        // prompt-recording assertions below read state `execute` already
        // finished setting before it ever started waiting.
        let bee_dir = tmp.path().join(".bee");
        let result_path = mailbox::result_path(&bee_dir, "job-1", 2);
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(
                &result_path,
                r#"{"status":"done","summary":"round 2 done","files_changed":[],"proof":"n/a"}"#,
            )
            .unwrap();
        });

        let result = execute(&opts, &fake);
        writer.join().unwrap();

        assert!(fake.start_calls.borrow().is_empty(), "--continue must never call agent_start");
        let prompts = fake.prompt_calls.borrow();
        assert_eq!(prompts.len(), 1, "expected exactly one agent_prompt call: {prompts:?}");
        assert_eq!(prompts[0].0, "job-1");
        // herding-brief-file D1: the prompt is a one-line pointer at
        // brief-2.txt; the round-2 brief body lives in the file.
        assert!(!prompts[0].1.contains('\n'), "pointer prompt is one line:\n{}", prompts[0].1);
        assert!(prompts[0].1.contains("brief-2.txt"), "pointer names brief-2.txt:\n{}", prompts[0].1);
        let brief_text = std::fs::read_to_string(mailbox::brief_path(
            &tmp.path().join(".bee"),
            "job-1",
            2,
        ))
        .unwrap();
        assert!(brief_text.contains("round 2: keep going"), "brief file missing the round 2 task");
        assert!(brief_text.contains("result-2.json"), "brief file does not name result-2.json");

        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.summary, "round 2 done"),
            other => panic!("expected Result, got {other:?}"),
        }
        assert_eq!(result.pane_id.as_deref(), Some("w1:p2"));
    }

    #[test]
    fn continue_waits_on_the_incremented_round_not_the_already_present_round_1() {
        let tmp = tempfile::tempdir().unwrap();
        // Round 1's result already exists (seed_job writes it) — a poll
        // that merely checked "any result present" would return
        // immediately with round 1's stale result. This test proves it
        // instead times out waiting specifically for round 2.
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        seed_ack(tmp.path(), "job-1", 2);
        let mut opts = continue_options(tmp.path(), false);
        opts.idle_timeout_secs = 1; // no round-2 result ever arrives; trips fast
        let fake = FakeHerdr::new();

        let result = execute(&opts, &fake);

        assert!(matches!(result.outcome, RunOutcome::TimedOutIdle(_)), "got {:?}", result.outcome);
    }

    #[test]
    fn continue_refuses_when_the_job_dir_is_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = continue_options(tmp.path(), false);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::ContinueRefused(ContinueRefusal::JobDirMissing { job_id }) => {
                assert_eq!(job_id, "job-1")
            }
            other => panic!("expected ContinueRefused(JobDirMissing), got {other:?}"),
        }
    }

    #[test]
    fn continue_refuses_when_there_is_no_prior_result() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 1 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 1,
            "pane_id": "w1:p2",
            "kind": "claude",
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();
        let opts = continue_options(tmp.path(), false);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::ContinueRefused(ContinueRefusal::NoPriorResult { job_id }) => {
                assert_eq!(job_id, "job-1")
            }
            other => panic!("expected ContinueRefused(NoPriorResult), got {other:?}"),
        }
    }

    #[test]
    fn continue_refuses_when_the_recorded_pane_is_gone() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        let opts = continue_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        fake.alive_panes = RefCell::new(Vec::new()); // w1:p2 no longer alive
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::ContinueRefused(ContinueRefusal::PaneGone { job_id, pane_id }) => {
                assert_eq!(job_id, "job-1");
                assert_eq!(pane_id.as_deref(), Some("w1:p2"));
            }
            other => panic!("expected ContinueRefused(PaneGone), got {other:?}"),
        }
        assert!(fake.prompt_calls.borrow().is_empty(), "a gone pane must never receive a prompt");
    }

    #[test]
    fn continue_refuses_when_job_is_cancelled_with_fix_line() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        let bee_dir = tmp.path().join(".bee");
        mailbox::write_mark(&bee_dir, "job-1", mailbox::Mark::Cancelled, "user").unwrap();
        let opts = continue_options(tmp.path(), false);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::ContinueRefused(refusal @ ContinueRefusal::Cancelled { job_id, mark }) => {
                assert_eq!(job_id, "job-1");
                assert_eq!(*mark, mailbox::Mark::Cancelled);
                let text = refusal.to_string();
                assert!(text.contains("FIX:"), "refusal must contain FIX line: {text}");
            }
            other => panic!("expected ContinueRefused(Cancelled), got {other:?}"),
        }
    }

    #[test]
    fn continue_refuses_when_job_is_cancel_pending_with_fix_line_naming_cancel() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        let bee_dir = tmp.path().join(".bee");
        mailbox::write_mark(&bee_dir, "job-1", mailbox::Mark::CancelPending, "user").unwrap();
        let opts = continue_options(tmp.path(), false);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::ContinueRefused(refusal @ ContinueRefusal::Cancelled { job_id, mark }) => {
                assert_eq!(job_id, "job-1");
                assert_eq!(*mark, mailbox::Mark::CancelPending);
                let text = refusal.to_string();
                assert!(text.contains("FIX:"), "refusal must contain FIX line: {text}");
                assert!(
                    text.contains("bee herding cancel job-1"),
                    "FIX line must name bee herding cancel <job-id>: {text}"
                );
            }
            other => panic!("expected ContinueRefused(Cancelled), got {other:?}"),
        }
    }

    #[test]
    fn continue_accepts_interrupted_and_clears_the_mark() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        seed_ack(tmp.path(), "job-1", 2);
        let bee_dir = tmp.path().join(".bee");
        mailbox::write_mark(&bee_dir, "job-1", mailbox::Mark::Interrupted, "user").unwrap();
        assert!(mailbox::read_mark(&bee_dir, "job-1").is_some());

        let result_path = mailbox::result_path(&bee_dir, "job-1", 2);
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(
                &result_path,
                r#"{"status":"done","summary":"resumed done","files_changed":[],"proof":"n/a"}"#,
            )
            .unwrap();
        });

        let opts = continue_options(tmp.path(), false);
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        writer.join().unwrap();

        assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
        assert_eq!(mailbox::read_mark(&bee_dir, "job-1"), None, "mark must be cleared on resume");
    }

    #[test]
    fn continue_with_dry_run_renders_the_round_n_plus_one_brief_and_sends_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        seed_job(tmp.path(), "job-1", "w1:p2", 1);
        let opts = continue_options(tmp.path(), true);
        // PanicHerdr: proves --continue --dry-run touches no PaneTransport method,
        // including pane_alive — the same "spawns no process" contract a
        // fresh --dry-run keeps.
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::DryRun(brief) => {
                assert!(brief.contains("round 2"), "brief does not name round 2:\n{brief}");
                assert!(brief.contains("result-2.json"), "brief does not name result-2.json:\n{brief}");
                assert!(brief.contains("round 2: keep going"), "brief missing the round 2 task:\n{brief}");
            }
            other => panic!("expected DryRun, got {other:?}"),
        }
        assert!(result.pane_id.is_none());
        assert!(!result.closed_pane);
    }

    // ─── herding-limit-pause (D3): same-round resume via --continue ────

    #[test]
    fn continue_resumes_same_round_clears_stamp_and_sends_resume_pointer_when_stamped_and_alive() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();

        // Seed job.json with paused_limit_at, limit_reset_hint, round 1, pane w1:p2
        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 1 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "pane_id": "w1:p2",
            "kind": "claude",
            "paused_limit_at": "2026-08-20T12:00:00Z",
            "limit_reset_hint": "You've hit your session limit · resets 6:20pm",
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();

        // Write brief-1.txt
        let brief_file = mailbox::brief_path(&bee_dir, "job-1", 1);
        std::fs::write(&brief_file, "round 1 brief text").unwrap();
        // Round 1's ack already exists from the original delivery, before
        // this pause ever happened — the resume nudge re-points at the
        // SAME round, so its receipt is already on disk (herding-prompt-stall D4).
        seed_ack(tmp.path(), "job-1", 1);

        let opts = continue_options(tmp.path(), false);
        let fake = FakeHerdr::new();

        // Simulate worker finishing round 1 shortly after the resume pointer is received
        let result_path = mailbox::result_path(&bee_dir, "job-1", 1);
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(
                &result_path,
                r#"{"status":"done","summary":"round 1 completed after limit pause","files_changed":[],"proof":"n/a"}"#,
            )
            .unwrap();
        });

        let result = execute(&opts, &fake);
        writer.join().unwrap();

        // 1. Agent start is never called
        assert!(fake.start_calls.borrow().is_empty(), "--continue must never call agent_start");

        // 2. Exactly one resume prompt was sent to the recorded pane
        let prompts = fake.prompt_calls.borrow();
        assert_eq!(prompts.len(), 1, "expected exactly one resume prompt call: {prompts:?}");
        assert_eq!(prompts[0].0, "job-1");
        let expected_result_path = mailbox::result_path(&bee_dir, "job-1", 1);
        assert!(
            prompts[0].1.contains("your session was paused by a usage limit; continue the task and write the round-1 result file at"),
            "prompt text mismatch: {}",
            prompts[0].1
        );
        assert!(prompts[0].1.contains(&expected_result_path.display().to_string()));

        // 3. job.json on disk had paused_limit_at and limit_reset_hint cleared
        let updated_job: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, "job-1")).unwrap()).unwrap();
        assert!(updated_job.get("paused_limit_at").is_none(), "paused_limit_at must be cleared");
        assert!(updated_job.get("limit_reset_hint").is_none(), "limit_reset_hint must be cleared");
        assert_eq!(updated_job["round"], 1);

        // 4. Execution outcome is the round-1 result
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.summary, "round 1 completed after limit pause"),
            other => panic!("expected Result, got {other:?}"),
        }
        assert_eq!(result.pane_id.as_deref(), Some("w1:p2"));
    }

    #[test]
    fn continue_refuses_typed_when_stamped_and_pane_is_gone() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();

        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 1 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 1,
            "pane_id": "w1:p2",
            "kind": "claude",
            "paused_limit_at": "2026-08-20T12:00:00Z",
            "limit_reset_hint": "usage limit",
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();

        let opts = continue_options(tmp.path(), false);
        let mut fake = FakeHerdr::new();
        fake.alive_panes = RefCell::new(Vec::new()); // w1:p2 is gone

        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::ContinueRefused(ContinueRefusal::PaneGone { job_id, pane_id }) => {
                assert_eq!(job_id, "job-1");
                assert_eq!(pane_id.as_deref(), Some("w1:p2"));
            }
            other => panic!("expected ContinueRefused(PaneGone), got {other:?}"),
        }
        assert!(fake.prompt_calls.borrow().is_empty(), "a gone pane must never receive a prompt");
    }

    #[test]
    fn continue_resumes_same_round_for_higher_round_when_stamped() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();

        // Round 1 result exists from prior round
        std::fs::write(
            mailbox::result_path(&bee_dir, "job-1", 1),
            r#"{"status":"done","summary":"round 1 done","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        // Job was paused in round 2
        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 2 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 2,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "pane_id": "w1:p2",
            "kind": "claude",
            "paused_limit_at": "2026-08-20T14:00:00Z",
            "limit_reset_hint": "hit your session limit",
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();

        let brief_file = mailbox::brief_path(&bee_dir, "job-1", 2);
        std::fs::write(&brief_file, "round 2 brief text").unwrap();
        // Round 2's ack already exists from the original delivery, before
        // this pause ever happened (herding-prompt-stall D4).
        seed_ack(tmp.path(), "job-1", 2);

        let opts = continue_options(tmp.path(), false);
        let fake = FakeHerdr::new();

        let result_path = mailbox::result_path(&bee_dir, "job-1", 2);
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(
                &result_path,
                r#"{"status":"done","summary":"round 2 completed after limit pause","files_changed":[],"proof":"n/a"}"#,
            )
            .unwrap();
        });

        let result = execute(&opts, &fake);
        writer.join().unwrap();

        let prompts = fake.prompt_calls.borrow();
        assert_eq!(prompts.len(), 1);
        let expected_result_path = mailbox::result_path(&bee_dir, "job-1", 2);
        assert!(prompts[0].1.contains("round-2 result file at"));
        assert!(prompts[0].1.contains(&expected_result_path.display().to_string()));

        let updated_job: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, "job-1")).unwrap()).unwrap();
        assert!(updated_job.get("paused_limit_at").is_none());
        assert_eq!(updated_job["round"], 2);

        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.summary, "round 2 completed after limit pause"),
            other => panic!("expected Result, got {other:?}"),
        }
    }

    // ─── liveness signals and died outcome ───────────────────────────────

    #[test]
    fn decide_poll_reports_died_when_liveness_armed() {
        assert_eq!(
            decide_poll(5_000, 0, 5_000, 60, 3_600, false, None, Some(Some(1234)), false),
            PollDecision::Died { pid: Some(1234) }
        );
        assert_eq!(
            decide_poll(5_000, 0, 5_000, 60, 3_600, false, None, Some(None), false),
            PollDecision::Died { pid: None }
        );
    }

    #[test]
    fn decide_poll_ceiling_takes_precedence_over_died_in_same_tick() {
        assert_eq!(
            decide_poll(3_600_000, 0, 3_599_000, 60, 3_600, false, None, Some(Some(1234)), false),
            PollDecision::TimedOutCeiling
        );
    }

    #[test]
    fn decide_poll_result_ready_takes_precedence_over_died_in_same_tick() {
        assert_eq!(
            decide_poll(0, 0, 0, 1, 1, true, None, Some(Some(1234)), false),
            PollDecision::ResultReady
        );
    }

    #[test]
    fn decide_poll_died_takes_precedence_over_stale_heartbeat_idle() {
        assert_eq!(
            decide_poll(61_000, 0, 0, 60, 3_600, false, None, Some(Some(1234)), false),
            PollDecision::Died { pid: Some(1234) }
        );
    }

    #[test]
    fn run_poll_loop_reports_died_after_three_consecutive_absent_reads() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                PollTick {
                    result_ready: false,
                    heartbeat_fresh: true,
                    pane_text: None,
                    liveness: Some(Liveness::Absent),
                    blocked: false,
                    mark: None,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Died { pid: None });
        assert_eq!(ticks, 3);
    }

    #[test]
    fn run_poll_loop_unknown_resets_absent_counter_preventing_died_on_interleave() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let liveness_sequence = [
            Some(Liveness::Absent),
            Some(Liveness::Absent),
            Some(Liveness::Unknown),
            Some(Liveness::Absent),
            Some(Liveness::Absent),
        ];
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                let liveness = if (ticks as usize) <= liveness_sequence.len() {
                    liveness_sequence[(ticks - 1) as usize]
                } else {
                    None
                };
                PollTick {
                    result_ready: ticks >= 6,
                    heartbeat_fresh: true,
                    pane_text: None,
                    liveness,
                    blocked: false,
                    mark: None,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(ticks, 6);
    }

    #[test]
    fn run_poll_loop_alive_resets_absent_counter_and_tracks_last_seen_pid() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let liveness_sequence = [
            Some(Liveness::Alive { pid: 4242 }),
            Some(Liveness::Absent),
            Some(Liveness::Absent),
            Some(Liveness::Absent),
        ];
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                let liveness = liveness_sequence[(ticks - 1) as usize];
                PollTick {
                    result_ready: false,
                    heartbeat_fresh: true,
                    pane_text: None,
                    liveness,
                    blocked: false,
                    mark: None,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::Died { pid: Some(4242) });
        assert_eq!(ticks, 4);
    }

    #[test]
    fn run_poll_loop_unknown_fails_open_and_continues_polling() {
        let mut ticks = 0u32;
        let mut clock = 0i64;
        let decision = run_poll_loop(
            0,
            60,
            3_600,
            Duration::from_millis(0),
            |_| {
                ticks += 1;
                PollTick {
                    result_ready: ticks >= 5,
                    heartbeat_fresh: true,
                    pane_text: None,
                    liveness: Some(Liveness::Unknown),
                    blocked: false,
                    mark: None,
                    silent_idle: false,
                }
            },
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(ticks, 5);
    }

    #[test]
    fn parse_process_info_identifies_alive_with_non_agent_name_when_pid_not_shell_pid() {
        let json = serde_json::json!({
            "result": {
                "process_info": {
                    "foreground_processes": [
                        {"name": "cargo", "pid": 2898247, "cmdline": "cargo test"}
                    ],
                    "shell_pid": 5952
                }
            }
        });
        assert_eq!(parse_process_info(&json), Liveness::Alive { pid: 2898247 });
    }

    #[test]
    fn parse_process_info_identifies_absent_when_only_shell_pid_in_foreground() {
        let json = serde_json::json!({
            "result": {
                "process_info": {
                    "foreground_processes": [
                        {"name": "bash", "pid": 5952}
                    ],
                    "shell_pid": 5952
                }
            }
        });
        assert_eq!(parse_process_info(&json), Liveness::Absent);
    }

    #[test]
    fn parse_process_info_identifies_absent_when_foreground_processes_empty() {
        let json = serde_json::json!({
            "result": {
                "process_info": {
                    "foreground_processes": [],
                    "shell_pid": 5952
                }
            }
        });
        assert_eq!(parse_process_info(&json), Liveness::Absent);
    }

    #[test]
    fn parse_process_info_fails_open_to_unknown_on_error_envelope_or_malformed_json() {
        let error_envelope = serde_json::json!({
            "error": "daemon unavailable"
        });
        assert_eq!(parse_process_info(&error_envelope), Liveness::Unknown);

        let missing_result = serde_json::json!({
            "status": "ok"
        });
        assert_eq!(parse_process_info(&missing_result), Liveness::Unknown);

        let missing_fg = serde_json::json!({
            "result": {
                "shell_pid": 5952
            }
        });
        assert_eq!(parse_process_info(&missing_fg), Liveness::Unknown);
    }

    #[test]
    fn died_outcome_keeps_the_pane_open_unless_close_always() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 60;
        opts.close_always = false;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.liveness_responses.borrow_mut() = vec![
            Liveness::Absent,
            Liveness::Absent,
            Liveness::Absent,
        ];
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Died { .. }), "got {:?}", result.outcome);
        assert!(!result.closed_pane, "pane must remain open as forensics");
        assert!(fake.closed.borrow().is_empty());
    }

    #[test]
    fn died_outcome_with_close_always_closes_pane() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.idle_timeout_secs = 60;
        opts.close_always = true;
        seed_ack(tmp.path(), &opts.job_id, 1);
        let fake = FakeHerdr::new();
        *fake.liveness_responses.borrow_mut() = vec![
            Liveness::Absent,
            Liveness::Absent,
            Liveness::Absent,
        ];
        let result = execute(&opts, &fake);
        assert!(matches!(result.outcome, RunOutcome::Died { .. }), "got {:?}", result.outcome);
        assert!(result.closed_pane, "pane must close when close_always is set");
        assert_eq!(fake.closed.borrow().as_slice(), ["w1:p2"]);
    }

    #[test]
    fn outcome_label_and_exit_code_for_died() {
        let died_outcome = RunOutcome::Died { pid: Some(12345) };
        assert_eq!(outcome_label(&died_outcome), "died");
        assert_eq!(exit_code_for(&died_outcome), ExitCode::FAILURE);
    }

    #[test]
    fn parse_options_parses_expertise_flag() {
        let opts = parse_options(&[
            "--task",
            "do something",
            "--expertise",
            "skills/foo.md :: purpose one :: read this to x\n/abs/bar.md :: purpose two :: read this to y",
        ])
        .unwrap();
        assert!(opts.has_explicit_expertise);
        assert_eq!(
            opts.expertise,
            vec![
                ExpertiseEntry {
                    path: "skills/foo.md".to_string(),
                    purpose: "purpose one".to_string(),
                    read_to: "read this to x".to_string(),
                },
                ExpertiseEntry {
                    path: "/abs/bar.md".to_string(),
                    purpose: "purpose two".to_string(),
                    read_to: "read this to y".to_string(),
                },
            ]
        );
    }

    #[test]
    fn parse_options_refuses_malformed_expertise_line() {
        let err1 = parse_options(&["--task", "x", "--expertise", "only one part"]).unwrap_err();
        assert!(err1.contains("malformed --expertise line"), "got: {err1}");
        assert!(err1.contains("only one part"), "got: {err1}");

        let err2 = parse_options(&["--task", "x", "--expertise", "part1 :: part2"]).unwrap_err();
        assert!(err2.contains("malformed --expertise line"), "got: {err2}");

        let err3 = parse_options(&["--task", "x", "--expertise", "part1 ::  :: part3"]).unwrap_err();
        assert!(err3.contains("malformed --expertise line"), "got: {err3}");
    }

    #[test]
    fn dry_run_brief_carries_expertise_section() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), true);
        opts.has_explicit_expertise = true;
        opts.expertise = vec![ExpertiseEntry {
            path: "skills/bee-swarming/SKILL.md".to_string(),
            purpose: "swarming contract".to_string(),
            read_to: "follow the worker protocol".to_string(),
        }];
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::DryRun(brief) => {
                assert!(brief.contains("# Expertise — read these before you start"));
                assert!(brief.contains("skills/bee-swarming/SKILL.md — swarming contract. Read it to follow the worker protocol."));
            }
            other => panic!("expected DryRun, got {other:?}"),
        }
    }

    #[test]
    fn continue_round_trip_keeps_job_json_expertise_when_no_fresh_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 1 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 1,
            "pane_id": "w1:p2",
            "kind": "fake",
            "expertise": [
                {
                    "path": "skills/ref.md",
                    "purpose": "reference docs",
                    "read_to": "understand rules"
                }
            ]
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, "job-1", 1),
            r#"{"status":"done","summary":"round 1 done","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let opts = continue_options(tmp.path(), true);
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::DryRun(brief) => {
                assert!(brief.contains("# Expertise — read these before you start"));
                assert!(brief.contains("skills/ref.md — reference docs. Read it to understand rules."));
            }
            other => panic!("expected DryRun, got {other:?}"),
        }
    }

    #[test]
    fn continue_round_trip_overrides_job_json_expertise_when_fresh_flag_given() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-1",
            "task": "round 1 task",
            "cwd": tmp.path().join("work").display().to_string(),
            "round": 1,
            "pane_id": "w1:p2",
            "kind": "fake",
            "expertise": [
                {
                    "path": "skills/old.md",
                    "purpose": "old ref",
                    "read_to": "old purpose"
                }
            ]
        });
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), serde_json::to_string(&job).unwrap()).unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, "job-1", 1),
            r#"{"status":"done","summary":"round 1 done","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let mut opts = continue_options(tmp.path(), true);
        opts.has_explicit_expertise = true;
        opts.expertise = vec![ExpertiseEntry {
            path: "skills/new.md".to_string(),
            purpose: "new ref".to_string(),
            read_to: "new purpose".to_string(),
        }];
        let result = execute(&opts, &PanicHerdr);
        match &result.outcome {
            RunOutcome::DryRun(brief) => {
                assert!(brief.contains("# Expertise — read these before you start"));
                assert!(brief.contains("skills/new.md — new ref. Read it to new purpose."));
                assert!(!brief.contains("skills/old.md"));
            }
            other => panic!("expected DryRun, got {other:?}"),
        }
    }

    #[test]
    fn run_poll_tick_projects_stalled_and_recovered_with_progress_lines() {
        // D2 (468c6cb8): alive + stale activity prints one stalled line,
        // a second stale tick prints nothing,
        // a fresh tick prints one recovered line,
        // then silence (working on next tick prints no line).
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "j1";
        let pane_id = "w1:p2";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": job_id,
            "task": "do something",
            "cwd": tmp.path().display().to_string(),
            "round": 1,
            "pane_id": pane_id,
            "kind": "fake",
        });
        std::fs::write(mailbox::job_path(&bee_dir, job_id), serde_json::to_string(&job).unwrap()).unwrap();

        let fake = FakeHerdr::new();
        *fake.liveness_responses.borrow_mut() = vec![
            Liveness::Alive { pid: 1234 },
            Liveness::Alive { pid: 1234 },
            Liveness::Alive { pid: 1234 },
            Liveness::Alive { pid: 1234 },
        ];

        let lines = std::cell::RefCell::new(Vec::new());
        let mut progress = |line: &str| lines.borrow_mut().push(line.to_string());

        // Tick 1: alive + stale activity -> prints one stalled line
        let stale = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        seed_activity(&bee_dir, job_id, "working", 1, &stale.to_rfc3339());
        let (status1, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 1, &fake, &mut progress);
        assert_eq!(status1.as_deref(), Some("stalled"));
        assert_eq!(lines.borrow().as_slice(), &["herding: job j1 stalled"]);

        // Tick 2: second stale tick -> prints nothing
        let (status2, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 2, &fake, &mut progress);
        assert_eq!(status2.as_deref(), Some("stalled"));
        assert_eq!(lines.borrow().as_slice(), &["herding: job j1 stalled"]);

        // Tick 3: fresh activity -> prints one recovered line
        let fresh = chrono::Utc::now();
        seed_activity(&bee_dir, job_id, "working", 1, &fresh.to_rfc3339());
        let (status3, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 3, &fake, &mut progress);
        assert_eq!(status3.as_deref(), Some("recovered"));
        assert_eq!(lines.borrow().as_slice(), &["herding: job j1 stalled", "herding: job j1 recovered"]);

        // Tick 4: fresh activity again -> followed by working with no extra line
        let (status4, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 4, &fake, &mut progress);
        assert_eq!(status4.as_deref(), Some("working"));
        assert_eq!(lines.borrow().as_slice(), &["herding: job j1 stalled", "herding: job j1 recovered"]);

        // Tick 5: repeated working -> silence
        let (status5, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 5, &fake, &mut progress);
        assert_eq!(status5.as_deref(), Some("working"));
        assert_eq!(lines.borrow().as_slice(), &["herding: job j1 stalled", "herding: job j1 recovered"]);
    }

    #[test]
    fn stalled_needs_both_stale_activity_and_live_pane_process() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "j-check";
        let pane_id = "w1:p2";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": job_id,
            "task": "do something",
            "cwd": tmp.path().display().to_string(),
            "round": 1,
            "pane_id": pane_id,
            "kind": "fake",
        });
        std::fs::write(mailbox::job_path(&bee_dir, job_id), serde_json::to_string(&job).unwrap()).unwrap();

        let lines = std::cell::RefCell::new(Vec::new());
        let mut progress = |line: &str| lines.borrow_mut().push(line.to_string());

        // Case 1: stale activity but process is Absent -> NOT stalled
        let stale = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        seed_activity(&bee_dir, job_id, "working", 1, &stale.to_rfc3339());
        let fake_absent = FakeHerdr::new();
        *fake_absent.liveness_responses.borrow_mut() = vec![Liveness::Absent];
        let (status, liveness) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 1, &fake_absent, &mut progress);
        assert_ne!(status.as_deref(), Some("stalled"));
        assert_eq!(liveness, Some(Liveness::Absent));
        assert!(lines.borrow().is_empty());

        // Case 2: stale activity but process is Unknown -> NOT stalled
        let fake_unknown = FakeHerdr::new();
        *fake_unknown.liveness_responses.borrow_mut() = vec![Liveness::Unknown];
        let (status, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 1, &fake_unknown, &mut progress);
        assert_ne!(status.as_deref(), Some("stalled"));
        assert!(lines.borrow().is_empty());

        // Case 3: alive process but activity is fresh -> NOT stalled
        let fake_alive = FakeHerdr::new();
        *fake_alive.liveness_responses.borrow_mut() = vec![Liveness::Alive { pid: 999 }];
        seed_activity(&bee_dir, job_id, "working", 1, &chrono::Utc::now().to_rfc3339());
        let (status, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 1, &fake_alive, &mut progress);
        assert_eq!(status.as_deref(), Some("working"));
        assert!(lines.borrow().is_empty());

        // Case 4: alive process but no activity file at all -> NOT stalled
        std::fs::remove_file(mailbox::activity_path(&bee_dir, job_id)).unwrap();
        let fake_alive2 = FakeHerdr::new();
        *fake_alive2.liveness_responses.borrow_mut() = vec![Liveness::Alive { pid: 999 }];
        let (status, _) = tick_d2_status(&bee_dir, job_id, pane_id, 1, now_ms(), 1, &fake_alive2, &mut progress);
        assert_ne!(status.as_deref(), Some("stalled"));
        assert!(lines.borrow().is_empty());
    }

    #[test]
    fn wait_for_round_driven_prints_stalled_and_recovered_in_poll_loop() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "j-loop";
        let pane_id = "w1:p2";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": job_id,
            "task": "do something",
            "cwd": tmp.path().display().to_string(),
            "round": 1,
            "pane_id": pane_id,
            "kind": "fake",
        });
        std::fs::write(mailbox::job_path(&bee_dir, job_id), serde_json::to_string(&job).unwrap()).unwrap();
        seed_ack(tmp.path(), job_id, 1);

        let stale = chrono::Utc::now() - chrono::Duration::seconds(mailbox::ACTIVITY_FRESHNESS_SECS + 30);
        seed_activity(&bee_dir, job_id, "working", 1, &stale.to_rfc3339());

        let fake = FakeHerdr::new();
        *fake.liveness_responses.borrow_mut() = vec![
            Liveness::Alive { pid: 555 },
            Liveness::Alive { pid: 555 },
            Liveness::Alive { pid: 555 },
            Liveness::Alive { pid: 555 },
        ];

        let mut lines = Vec::new();
        let mut loop_ticks = 0;
        let bee_dir_clone = bee_dir.clone();
        let job_id_str = job_id.to_string();

        let decision = wait_for_round_driven(
            &bee_dir,
            job_id,
            pane_id,
            1,
            now_ms(),
            60,
            3600,
            &fake,
            Duration::from_millis(0),
            |_| {
                loop_ticks += 1;
                if loop_ticks == 3 {
                    // Update activity to fresh on iteration 3
                    seed_activity(&bee_dir_clone, &job_id_str, "working", 1, &chrono::Utc::now().to_rfc3339());
                }
                if loop_ticks == 5 {
                    // Write result file on iteration 5 to end the loop
                    std::fs::write(
                        mailbox::result_path(&bee_dir_clone, &job_id_str, 1),
                        r#"{"status":"done","summary":"all done","files_changed":[],"proof":"test"}"#,
                    ).unwrap();
                }
            },
            &mut |line| lines.push(line.to_string()),
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(lines, vec!["herding: job j-loop stalled", "herding: job j-loop recovered"]);
    }

    // ─── D6: git handoff block on done and blocked envelopes ────────────

    #[test]
    fn git_block_with_one_commit_ahead_and_one_dirty_file_attaches_to_done_and_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let main_dir = tmp.path().join("main");
        std::fs::create_dir_all(&main_dir).unwrap();

        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());

        std::fs::write(main_dir.join("base.txt"), "base").unwrap();
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["add", "base.txt"])
            .status()
            .unwrap()
            .success());
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args([
                "-c", "user.email=bee@example.com",
                "-c", "user.name=bee",
                "-c", "commit.gpgSign=false",
                "commit", "-q", "-m", "initial commit"
            ])
            .status()
            .unwrap()
            .success());

        let work_dir = tmp.path().join("work");
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["worktree", "add", "-q", "-b", "feature"])
            .arg(&work_dir)
            .status()
            .unwrap()
            .success());

        // One commit ahead in work_dir
        std::fs::write(work_dir.join("committed.txt"), "committed").unwrap();
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&work_dir)
            .args(["add", "committed.txt"])
            .status()
            .unwrap()
            .success());
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&work_dir)
            .args([
                "-c", "user.email=bee@example.com",
                "-c", "user.name=bee",
                "-c", "commit.gpgSign=false",
                "commit", "-q", "-m", "feature commit"
            ])
            .status()
            .unwrap()
            .success());

        // One dirty file in work_dir
        std::fs::write(work_dir.join("dirty.txt"), "dirty").unwrap();

        let block = git_block(&work_dir, &main_dir).expect("git_block must succeed for git worktree");
        assert_eq!(block.get("branch").and_then(Value::as_str), Some("feature"));
        assert_eq!(block.get("ahead").and_then(Value::as_u64), Some(1));
        assert_eq!(block.get("dirty").and_then(Value::as_bool), Some(true));
        assert_eq!(
            block.get("changed_paths").cloned(),
            Some(serde_json::json!(["committed.txt", "dirty.txt"]))
        );

        let mut opts = test_options(&main_dir, false);
        opts.cwd = work_dir.clone();

        let done_res = ExecResult {
            outcome: RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Done,
                summary: "done".to_string(),
                files_changed: vec!["worker_reported.txt".to_string()],
                proof: "test — green".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                report_path: None,
                report_note: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                question: None,
            })),
            pane_id: Some("p1".to_string()),
            closed_pane: true,
        };
        let env_done = result_envelope(&opts, &done_res, "herdr", None);
        assert!(env_done.get("git").is_some(), "git key must attach on done");
        assert_eq!(env_done["git"]["ahead"], 1);
        assert_eq!(env_done["git"]["dirty"], true);
        assert_eq!(env_done["git"]["changed_paths"], serde_json::json!(["committed.txt", "dirty.txt"]));
        assert_eq!(env_done["files_changed"], serde_json::json!(["worker_reported.txt"]), "files_changed stays untouched");

        let blocked_res = ExecResult {
            outcome: RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Blocked,
                summary: "blocked".to_string(),
                files_changed: vec!["worker_reported.txt".to_string()],
                proof: "n/a".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                report_path: None,
                report_note: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                question: None,
            })),
            pane_id: Some("p1".to_string()),
            closed_pane: false,
        };
        let env_blocked = result_envelope(&opts, &blocked_res, "herdr", None);
        assert!(env_blocked.get("git").is_some(), "git key must attach on blocked");
        assert_eq!(env_blocked["git"]["ahead"], 1);
        assert_eq!(env_blocked["git"]["dirty"], true);
    }

    #[test]
    fn non_git_temp_dir_yields_no_git_key_in_result_envelope() {
        let tmp = tempfile::tempdir().unwrap();
        let non_git = tmp.path().join("non_git");
        std::fs::create_dir_all(&non_git).unwrap();

        assert!(git_block(&non_git, tmp.path()).is_none());

        let mut opts = test_options(tmp.path(), false);
        opts.cwd = non_git;
        let done_res = ExecResult {
            outcome: RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Done,
                summary: "done".to_string(),
                files_changed: vec![],
                proof: "test — green".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                report_path: None,
                report_note: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                question: None,
            })),
            pane_id: None,
            closed_pane: false,
        };
        let env = result_envelope(&opts, &done_res, "herdr", None);
        assert!(env.get("git").is_none(), "non-git dir yields no git key");
    }

    #[test]
    fn died_envelope_never_carries_git_key() {
        let tmp = tempfile::tempdir().unwrap();
        let main_dir = tmp.path().join("main");
        std::fs::create_dir_all(&main_dir).unwrap();
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());

        let mut opts = test_options(&main_dir, false);
        opts.cwd = main_dir;
        let died_res = ExecResult {
            outcome: RunOutcome::Died { pid: Some(1234) },
            pane_id: Some("p1".to_string()),
            closed_pane: false,
        };
        let env = result_envelope(&opts, &died_res, "herdr", None);
        assert!(env.get("git").is_none(), "died envelope never carries git key");
    }

    #[test]
    fn git_block_porcelain_rename_keeps_dest_path() {
        let tmp = tempfile::tempdir().unwrap();
        let main_dir = tmp.path().join("main");
        std::fs::create_dir_all(&main_dir).unwrap();
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());

        std::fs::write(main_dir.join("old.txt"), "content").unwrap();
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["add", "old.txt"])
            .status()
            .unwrap()
            .success());
        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args([
                "-c", "user.email=bee@example.com",
                "-c", "user.name=bee",
                "-c", "commit.gpgSign=false",
                "commit", "-q", "-m", "init"
            ])
            .status()
            .unwrap()
            .success());

        assert!(std::process::Command::new("git")
            .arg("-C")
            .arg(&main_dir)
            .args(["mv", "old.txt", "new.txt"])
            .status()
            .unwrap()
            .success());

        let block = git_block(&main_dir, &main_dir).expect("git_block should succeed");
        assert_eq!(block.get("dirty").and_then(Value::as_bool), Some(true));
        assert_eq!(
            block.get("changed_paths").cloned(),
            Some(serde_json::json!(["new.txt"]))
        );
    }

    #[test]
    fn pihp_unique_job_id_concurrent_allocations_in_one_process_are_unique() {
        use std::collections::HashSet;
        use std::sync::{Arc, Barrier, Mutex};
        use std::thread;

        let thread_count = 64;
        let barrier = Arc::new(Barrier::new(thread_count));
        let seen = Arc::new(Mutex::new(HashSet::new()));
        let mut handles = Vec::new();

        for _ in 0..thread_count {
            let b = Arc::clone(&barrier);
            let s = Arc::clone(&seen);
            handles.push(thread::spawn(move || {
                b.wait();
                let opts = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
                s.lock().unwrap().insert(opts.job_id);
            }));
        }

        for h in handles {
            h.join().unwrap();
        }

        let allocated = seen.lock().unwrap();
        assert_eq!(
            allocated.len(),
            thread_count,
            "expected {thread_count} unique job ids, but got {} due to collisions: {:?}",
            allocated.len(),
            *allocated
        );
    }

    #[test]
    fn pihp_unique_job_id_includes_pid_and_counter() {
        let opts = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
        let pid = std::process::id();
        let parts: Vec<&str> = opts.job_id.split('-').collect();
        assert!(
            parts.len() >= 4,
            "expected job id format 'job-<millis>-<pid>-<seq>', got: {}",
            opts.job_id
        );
        assert_eq!(parts[0], "job");
        assert!(parts[1].parse::<i64>().is_ok(), "millis segment should parse as i64");
        assert_eq!(parts[2], pid.to_string(), "pid segment should match process id");
        assert!(parts[3].parse::<u64>().is_ok(), "counter segment should parse as u64");
    }

    #[test]
    fn pihp_unique_job_id_explicit_and_continue_ids_do_not_change() {
        let explicit = parse_options(&[
            "--task", "t",
            "--main-root", ".",
            "--job-id", "custom-job-123",
        ])
        .unwrap();
        assert_eq!(explicit.job_id, "custom-job-123");
        assert!(!explicit.is_continue);

        let continued = parse_options(&[
            "--task", "t",
            "--main-root", ".",
            "--continue", "cont-job-456",
        ])
        .unwrap();
        assert_eq!(continued.job_id, "cont-job-456");
        assert!(continued.is_continue);
    }

    #[test]
    fn pihp_unique_job_id_parse_options_uses_allocator_only_when_no_id_supplied() {
        let explicit = parse_options(&[
            "--task", "t",
            "--main-root", ".",
            "--job-id", "explicit-job-789",
        ])
        .unwrap();
        assert_eq!(explicit.job_id, "explicit-job-789");

        let continued = parse_options(&[
            "--task", "t",
            "--main-root", ".",
            "--continue", "cont-job-789",
        ])
        .unwrap();
        assert_eq!(continued.job_id, "cont-job-789");

        let default_allocated = parse_options(&[
            "--task", "t",
            "--main-root", ".",
        ])
        .unwrap();
        let pid = std::process::id();
        assert!(
            default_allocated.job_id.starts_with("job-"),
            "default job id should start with job-"
        );
        assert!(
            default_allocated.job_id.contains(&format!("-{pid}-")),
            "default job id should contain process id"
        );
    }

    const CHILD_JOB_ID_ENV: &str = "BEE_TEST_PIHP_UNIQUE_JOB_ID_CHILD";

    #[test]
    fn pihp_unique_job_id_child_process_helper() {
        if std::env::var(CHILD_JOB_ID_ENV).is_ok() {
            use std::io::Write;
            let opts = parse_options(&["--task", "t", "--main-root", "."]).unwrap();
            println!("JOB_ID:{}", opts.job_id);
            let _ = std::io::stdout().flush();
            std::process::exit(0);
        }
    }

    #[test]
    fn pihp_unique_job_id_concurrent_cli_processes_cannot_share_default_id() {
        let exe = match std::env::current_exe() {
            Ok(path) => path,
            Err(_) => return,
        };

        let process_count = 8;
        let mut children = Vec::new();

        for _ in 0..process_count {
            let child = std::process::Command::new(&exe)
                .args(["herding::run::tests::pihp_unique_job_id_child_process_helper", "--nocapture"])
                .env(CHILD_JOB_ID_ENV, "1")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(child) = child {
                children.push(child);
            }
        }

        assert_eq!(children.len(), process_count, "failed to spawn test child processes");

        let mut job_ids = std::collections::HashSet::new();
        let mut pids = std::collections::HashSet::new();

        for child in children {
            let pid = child.id();
            pids.insert(pid);
            let output = child.wait_with_output().expect("wait for child process");
            assert!(output.status.success(), "child process failed");
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut found_job_id = None;
            for line in stdout.lines() {
                if let Some(pos) = line.find("JOB_ID:") {
                    found_job_id = Some(line[pos + "JOB_ID:".len()..].trim().to_string());
                    break;
                }
            }
            let job_id = found_job_id.expect("child process should emit JOB_ID:<id>");
            assert!(
                job_id.contains(&format!("-{pid}-")),
                "job id {job_id} must contain child process id {pid}"
            );
            job_ids.insert(job_id);
        }

        assert_eq!(pids.len(), process_count, "all concurrent child processes must have distinct pids");
        assert_eq!(
            job_ids.len(),
            process_count,
            "all concurrent child processes must produce unique job ids, got: {:?}",
            job_ids
        );
    }

    #[test]
    fn ledger_outcome_appends_second_row_with_matching_outcome_and_preserves_first_row() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.status, MailboxStatus::Done),
            other => panic!("expected Result(done), got {other:?}"),
        }

        let ledger_path = bee_dir.join("wave-ledger.jsonl");
        let content = std::fs::read_to_string(&ledger_path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "must append a second wave-ledger row; got:\n{content}");

        let row1: Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(row1["wave_id"], opts.job_id);
        assert!(row1["workers"][0]["outcome"].is_null(), "first row must have null outcome: {}", lines[0]);
        let first_row_raw = lines[0];

        let row2: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(row2["wave_id"], opts.job_id);
        assert_eq!(row2["started_at"], row1["started_at"], "second row must keep same started_at");
        assert_eq!(row2["workers"][0]["name"], row1["workers"][0]["name"]);
        assert_eq!(row2["workers"][0]["pane_id"], row1["workers"][0]["pane_id"]);
        assert_eq!(row2["workers"][0]["worktree"], row1["workers"][0]["worktree"]);
        assert_eq!(row2["workers"][0]["task"], row1["workers"][0]["task"]);

        let expected_label = outcome_label(&result.outcome);
        assert_eq!(row2["workers"][0]["outcome"], expected_label);
        let envelope = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(row2["workers"][0]["outcome"], envelope["outcome"]);

        let full_text = std::fs::read_to_string(&ledger_path).unwrap();
        assert!(full_text.starts_with(first_row_raw), "first row bytes must remain unchanged on disk");
    }

    #[test]
    fn ledger_outcome_blocked_with_report_fills_evidence() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let report_file = dir.join("report-1.md");
        std::fs::write(&report_file, "# Deliverable\n").unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            serde_json::json!({
                "status": "blocked",
                "summary": "blocked",
                "files_changed": [],
                "proof": "n/a",
                "report_path": report_file.display().to_string()
            })
            .to_string(),
        )
        .unwrap();
        let fake = FakeHerdr::new();
        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.status, MailboxStatus::Blocked),
            other => panic!("expected Result(blocked), got {other:?}"),
        }

        let ledger_path = bee_dir.join("wave-ledger.jsonl");
        let content = std::fs::read_to_string(&ledger_path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "must append a second wave-ledger row; got:\n{content}");

        let row2: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(row2["workers"][0]["outcome"], "blocked");
        assert_eq!(
            row2["workers"][0]["evidence"].as_str().unwrap(),
            report_file.display().to_string()
        );
    }

    #[test]
    fn ledger_outcome_append_failure_leaves_run_outcome_and_exit_code_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let fake = FakeHerdr::new();
        let ledger_path = bee_dir.join("wave-ledger.jsonl");
        std::fs::create_dir_all(&ledger_path).unwrap();

        let result = execute(&opts, &fake);
        match &result.outcome {
            RunOutcome::Result(r) => assert_eq!(r.status, MailboxStatus::Done),
            other => panic!("expected Result(done) even when ledger append fails, got {other:?}"),
        }
        let exit = exit_code_for(&result.outcome);
        assert_eq!(exit, std::process::ExitCode::SUCCESS);
    }

    // ─── Idempotent Herding Receipts (ihr-2) Pre-flight Tests ────────────

    #[test]
    fn replay_with_matching_digest_returns_stored_receipt_and_spawns_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-replay-1");
        std::fs::create_dir_all(&mbox).unwrap();
        // BELT (herding-preflight-test-seam): an illegal transport in THIS temp
        // root, so that if the pre-flight ever regresses and falls through,
        // `run` refuses at transport selection instead of splitting a real pane
        // and starting a real agent. The comment this replaces assumed a bare
        // tempdir could not spawn; it could, and it did — 12 leaked sessions.
        std::fs::write(bee_dir.join("config.json"), r#"{"herding":{"transport":"nope"}}"#).unwrap();


        let result_content = r#"{"status":"done","summary":"stored result summary","files_changed":["src/lib.rs"],"proof":"cargo test — green:unit — lib"}"#;
        std::fs::write(mbox.join("result-1.json"), result_content).unwrap();

        // Write matching digest for task "same task" and empty files
        let digest = mailbox::dispatch_digest("same task", &Vec::<String>::new());
        std::fs::write(mbox.join("digest-1.sha256"), &digest).unwrap();

        let session_inbox = bee_dir.join("result-inbox").join("sess-test");
        std::fs::create_dir_all(&session_inbox).unwrap();

        // When run() is called for this dispatch, it must return SUCCESS, write inbox marker, and spawn nothing.
        // If it attempted to spawn, it would fail because no transport / agent is configured in this temp root.
        let exit = run(&[
            "--task", "same task",
            "--job-id", "job-replay-1",
            "--main-root", &root,
            "--inbox-session", "sess-test",
            "--json",
        ]);

        assert_eq!(exit, ExitCode::SUCCESS, "replay with matching digest must exit SUCCESS");
        assert!(session_inbox.join("job-replay-1.json").exists(), "replay must write inbox marker");
        assert!(!mbox.join("job.json").exists(), "replay must spawn nothing (no job.json)");
    }

    #[test]
    fn replay_with_differing_digest_refuses_loudly_and_spawns_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-diff-1");
        std::fs::create_dir_all(&mbox).unwrap();
        // BELT (herding-preflight-test-seam): an illegal transport in THIS temp
        // root, so that if the pre-flight ever regresses and falls through,
        // `run` refuses at transport selection instead of splitting a real pane
        // and starting a real agent. The comment this replaces assumed a bare
        // tempdir could not spawn; it could, and it did — 12 leaked sessions.
        std::fs::write(bee_dir.join("config.json"), r#"{"herding":{"transport":"nope"}}"#).unwrap();


        std::fs::write(
            mbox.join("result-1.json"),
            r#"{"status":"done","summary":"orig","files_changed":[],"proof":"p"}"#,
        ).unwrap();
        std::fs::write(mbox.join("digest-1.sha256"), "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef").unwrap();

        let exit = run(&[
            "--task", "different task",
            "--job-id", "job-diff-1",
            "--main-root", &root,
            "--json",
        ]);

        assert_eq!(exit, ExitCode::FAILURE, "differing digest must refuse with FAILURE");
        assert!(!mbox.join("job.json").exists(), "refusal must spawn nothing");
    }

    #[test]
    fn replay_with_missing_digest_returns_stored_receipt_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-legacy-1");
        std::fs::create_dir_all(&mbox).unwrap();
        // BELT (herding-preflight-test-seam): an illegal transport in THIS temp
        // root, so that if the pre-flight ever regresses and falls through,
        // `run` refuses at transport selection instead of splitting a real pane
        // and starting a real agent. The comment this replaces assumed a bare
        // tempdir could not spawn; it could, and it did — 12 leaked sessions.
        std::fs::write(bee_dir.join("config.json"), r#"{"herding":{"transport":"nope"}}"#).unwrap();


        std::fs::write(
            mbox.join("result-1.json"),
            r#"{"status":"done","summary":"legacy result","files_changed":[],"proof":"p"}"#,
        ).unwrap();
        // No digest file is present (344 legacy mailboxes case)

        let exit = run(&[
            "--task", "any task",
            "--job-id", "job-legacy-1",
            "--main-root", &root,
            "--json",
        ]);

        assert_eq!(exit, ExitCode::SUCCESS, "legacy mailbox with no digest must return receipt");
        assert!(!mbox.join("job.json").exists(), "must spawn nothing");
    }

    #[test]
    fn replay_with_unreadable_digest_decides_proceed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-unreadable-1");
        std::fs::create_dir_all(&mbox).unwrap();

        std::fs::write(
            mbox.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"p"}"#,
        ).unwrap();
        // Make digest-1.sha256 a directory so read_to_string fails
        std::fs::create_dir_all(mbox.join("digest-1.sha256")).unwrap();

        // Assert the DECISION, never `run` — `run` builds the real transport,
        // so calling it here would split a real pane and start a real agent
        // against a brief in this tempdir, which is dropped a line later.
        let opts = parse_options(&[
            "--task", "any task",
            "--job-id", "job-unreadable-1",
            "--main-root", &root,
            "--json",
        ]).unwrap();

        assert_eq!(
            preflight_receipt(&bee_dir, &opts),
            PreflightAction::Proceed,
            "an unreadable digest must fail OPEN: an I/O fault never refuses a dispatch",
        );
    }

    #[test]
    fn job_with_brief_but_no_result_decides_proceed() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-crashed-1");
        std::fs::create_dir_all(&mbox).unwrap();

        // Brief exists, but worker crashed before result
        std::fs::write(mbox.join("brief-1.txt"), "some brief").unwrap();

        let opts = parse_options(&[
            "--task", "same task",
            "--job-id", "job-crashed-1",
            "--main-root", &root,
            "--json",
        ]).unwrap();

        // No result-1.json, so this is not a replay: a worker that died after
        // its brief must stay re-runnable under its own id.
        assert_eq!(
            preflight_receipt(&bee_dir, &opts),
            PreflightAction::Proceed,
            "a brief with no result is a crashed job, not a replay",
        );
    }

    #[test]
    fn continue_at_round_2_with_same_task_proceeds_and_is_not_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-cont-1");
        std::fs::create_dir_all(&mbox).unwrap();

        // Round 1 has result and digest
        std::fs::write(
            mbox.join("result-1.json"),
            r#"{"status":"done","summary":"r1","files_changed":[],"proof":"p"}"#,
        ).unwrap();
        let digest = mailbox::dispatch_digest("same task", &Vec::<String>::new());
        std::fs::write(mbox.join("digest-1.sha256"), &digest).unwrap();

        // --continue resolves to round 2, which has no result-2.json, so it
        // proceeds and is NEVER refused as a round-1 conflict. A pre-flight
        // that assumed round 1 here would refuse EVERY continue, on every
        // transport — which is why this case is asserted on the decision
        // itself rather than on an exit code that several paths can produce.
        let opts = parse_options(&[
            "--task", "same task",
            "--continue", "job-cont-1",
            "--main-root", &root,
            "--json",
        ]).unwrap();

        assert_eq!(
            preflight_receipt(&bee_dir, &opts),
            PreflightAction::Proceed,
            "a continue at round 2 must proceed, never read round 1's receipt as a conflict",
        );
    }

    /// The leak this seam exists to prevent (herding-preflight-test-seam).
    /// Three tests once called `run` to check a decision; `run` builds the real
    /// transport, so each `cargo test` split a real pane and started a real
    /// agent against a brief in a tempdir that was already gone. This pins the
    /// shape that made it impossible: the decision is reachable without `run`.
    #[test]
    fn the_preflight_decision_is_reachable_without_building_a_transport() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().display().to_string();
        let bee_dir = tmp.path().join(".bee");
        let mbox = bee_dir.join("mailbox").join("job-seam-1");
        std::fs::create_dir_all(&mbox).unwrap();
        std::fs::write(
            mbox.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"p"}"#,
        ).unwrap();
        let digest = mailbox::dispatch_digest("same task", &Vec::<String>::new());
        std::fs::write(mbox.join("digest-1.sha256"), &digest).unwrap();

        let opts = parse_options(&[
            "--task", "same task",
            "--job-id", "job-seam-1",
            "--main-root", &root,
            "--json",
        ]).unwrap();

        // Every one of the five outcomes is decidable here, with no transport
        // constructed and no process started.
        assert_eq!(
            preflight_receipt(&bee_dir, &opts),
            PreflightAction::ReturnReceipt { round: 1 },
        );
    }

    // ─── Post-flight Cap Check (herding-cap-check, hcapc-1) ──────────────

    fn seed_capped_cell(main_root: &Path, id: &str) {
        let dir = main_root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(format!("{id}.json")),
            serde_json::json!({
                "id": id,
                "feature": "demo",
                "role": "code",
                "title": "t",
                "status": "capped",
                "trace": {
                    "worker": "w-job-1",
                    "capped_at": "2026-09-20T14:00:00.000Z"
                }
            })
            .to_string(),
        )
        .unwrap();
    }

    fn done_outcome() -> RunOutcome {
        RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "did work".to_string(),
            files_changed: vec!["file.rs".to_string()],
            proof: "cargo test — green:unit — test".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }))
    }

    #[test]
    fn postflight_cap_check_refuses_claimed_success_with_uncapped_cell() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "cell-1"); // status: claimed, no capped_at
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &outcome),
            PostflightCapAction::Refuse {
                cell_id: "cell-1".to_string()
            }
        );
    }

    #[test]
    fn postflight_cap_check_proceeds_when_cell_is_capped() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_capped_cell(main_root, "cell-1");
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &outcome),
            PostflightCapAction::Proceed
        );
    }

    #[test]
    fn postflight_cap_check_proceeds_on_blocked_result_with_uncapped_cell() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "cell-1"); // uncapped
        let outcome = RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Blocked,
            summary: "blocked on something".to_string(),
            files_changed: vec![],
            proof: "n/a".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }));

        // Cap check proceeds (does not refuse); exit_code_for handles the blocked outcome
        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &outcome),
            PostflightCapAction::Proceed
        );
        assert_eq!(exit_code_for(&outcome), ExitCode::FAILURE);
    }

    #[test]
    fn postflight_cap_check_proceeds_when_no_cell_id() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "cell-1"); // uncapped cell on disk, but no cell_id
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, None, &outcome),
            PostflightCapAction::Proceed
        );
    }

    #[test]
    fn postflight_cap_check_falls_open_on_missing_cell_file() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, Some("missing-cell"), &outcome),
            PostflightCapAction::Proceed
        );
    }

    #[test]
    fn postflight_cap_check_falls_open_on_unparseable_cell_file() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let dir = main_root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("corrupt-cell.json"), "{ broken json").unwrap();
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, Some("corrupt-cell"), &outcome),
            PostflightCapAction::Proceed
        );
    }

    #[test]
    fn postflight_cap_check_proceeds_on_non_done_outcomes() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "cell-1");

        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &RunOutcome::TimedOutCeiling),
            PostflightCapAction::Proceed
        );
        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &RunOutcome::Died { pid: Some(123) }),
            PostflightCapAction::Proceed
        );
        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &RunOutcome::DryRun("brief".to_string())),
            PostflightCapAction::Proceed
        );
    }

    fn setup_cap_test_fixture(tmp: &Path, feature: &str, cell_id: &str, job_id: &str) -> (PathBuf, PathBuf) {
        let tmp = dunce::canonicalize(tmp).unwrap_or_else(|_| tmp.to_path_buf());
        let main = tmp.join("main");
        std::fs::create_dir_all(main.join(".bee").join("cells")).unwrap();
        std::fs::create_dir_all(main.join(".bee").join("mailbox")).unwrap();
        std::fs::create_dir_all(main.join(".bee").join("runtime")).unwrap();
        std::fs::write(main.join("file.txt"), "base\n").unwrap();

        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["init", "-q", "-b", "main"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["config", "user.email", "a@b.c"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["config", "user.name", "t"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["config", "commit.gpgSign", "false"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["add", "-A"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["commit", "-qm", "initial commit"])
            .status()
            .unwrap();

        let wt = tmp.join("wt");
        std::process::Command::new("git")
            .arg("-C")
            .arg(&main)
            .args(["worktree", "add", "-q", wt.to_str().unwrap(), "-b", "feat-wt"])
            .status()
            .unwrap();
        std::fs::write(
            main.join(".bee").join("runtime").join("worktree-grants.json"),
            "{\"wt\": true}\n",
        )
        .unwrap();
        std::fs::create_dir_all(wt.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            wt.join(".bee").join("runtime").join("worktree-identity.json"),
            format!("{{\"feature\": \"{feature}\"}}\n"),
        )
        .unwrap();

        std::fs::write(wt.join("file.txt"), "updated\n").unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&wt)
            .args(["add", "file.txt"])
            .status()
            .unwrap();
        std::process::Command::new("git")
            .arg("-C")
            .arg(&wt)
            .args(["commit", "-qm", &format!("worker commit\n\ncell: {cell_id}")])
            .status()
            .unwrap();

        let cell_val = serde_json::json!({
            "id": cell_id,
            "feature": feature,
            "title": "job cell",
            "action": "do work",
            "verify": "cargo test",
            "lane": "tiny",
            "status": "claimed",
            "deps": [],
            "files": ["file.txt"],
            "trace": { "worker": "w-worker" },
        });
        std::fs::write(
            main.join(".bee").join("cells").join(format!("{cell_id}.json")),
            serde_json::to_string(&cell_val).unwrap(),
        )
        .unwrap();

        let job_dir = main.join(".bee").join("mailbox").join(job_id);
        std::fs::create_dir_all(&job_dir).unwrap();
        let job_json = serde_json::json!({
            "job_id": job_id,
            "cell_id": cell_id,
            "cwd": wt.to_string_lossy().to_string(),
        });
        std::fs::write(
            job_dir.join("job.json"),
            serde_json::to_string(&job_json).unwrap(),
        )
        .unwrap();

        (main, wt)
    }

    fn write_cap_test_result(main: &Path, job_id: &str, proof: &str) {
        let job_dir = main.join(".bee").join("mailbox").join(job_id);
        let res = serde_json::json!({
            "round": 1,
            "status": "done",
            "summary": "completed work",
            "files_changed": ["file.txt"],
            "proof": proof,
            "report_path": "report-1.md"
        });
        std::fs::write(
            job_dir.join("result-1.json"),
            serde_json::to_string(&res).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn done_result_with_commit_and_green_proof_is_capped_by_herding_run_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let cell_id = "cell-cap-1";
        let job_id = "job-cap-1";
        let (main, wt) = setup_cap_test_fixture(tmp.path(), "feat-cap", cell_id, job_id);
        write_cap_test_result(&main, job_id, "cargo test — green:unit — test reason");

        let mut opts = test_options(&main, false);
        opts.job_id = job_id.to_string();
        opts.cell_id = Some(cell_id.to_string());
        opts.cwd = wt;

        let outcome = RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "completed work".to_string(),
            files_changed: vec!["file.txt".to_string()],
            proof: "cargo test — green:unit — test reason".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }));

        assert_eq!(
            try_cap_finished_cell(&opts, cell_id, &outcome),
            PostflightCapResult::Capped
        );

        let cell_raw = std::fs::read_to_string(main.join(".bee").join("cells").join(format!("{cell_id}.json"))).unwrap();
        let cell_val: Value = serde_json::from_str(&cell_raw).unwrap();
        assert_eq!(cell_val["status"], "capped");
        assert!(cell_val["trace"]["capped_at"].as_str().is_some_and(|s| !s.is_empty()));
    }

    fn auto_settle_answers_fixture(tmp: &Path, cell_id: &str, job_id: &str) -> (PathBuf, PathBuf) {
        let (main, wt) = setup_cap_test_fixture(tmp, "feat-cap", cell_id, job_id);
        let area = main.join("docs/knowledge/areas/demo");
        std::fs::create_dir_all(&area).unwrap();
        std::fs::write(
            area.join("overview.md"),
            "---\ntype: bee.area\ntitle: demo\ntags: []\nbee:\n  id: area-demo\n  areas: [demo]\n  owns.code: [file.txt]\n  owns.skills: [skills/demo/SKILL.md]\n  owns.tests: []\n---\ndemo overview.\n",
        )
        .unwrap();
        std::fs::create_dir_all(main.join(".bee/logs")).unwrap();
        std::fs::write(
            main.join(".bee/logs/dispatch.jsonl"),
            format!("{{\"cell\":\"{cell_id}\",\"principles_arm\":\"principles\"}}\n"),
        )
        .unwrap();
        (main, wt)
    }

    fn auto_settle_answers_outcome(proof: &str, principles_used: Option<Vec<String>>, sync_ack: Option<&str>) -> RunOutcome {
        RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "completed work".to_string(),
            files_changed: vec!["file.txt".to_string()],
            proof: proof.to_string(),
            knowledge_used: None,
            principles_used,
            sync_ack: sync_ack.map(str::to_string),
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }))
    }

    #[test]
    fn auto_settle_answers_cap_a_principles_arm_cell_the_sync_door_would_refuse() {
        let tmp = tempfile::tempdir().unwrap();
        let cell_id = "cell-ans-1";
        let job_id = "job-ans-1";
        let (main, wt) = auto_settle_answers_fixture(tmp.path(), cell_id, job_id);
        let proof = "cargo test — green:unit — test reason";
        let job_dir = main.join(".bee").join("mailbox").join(job_id);
        std::fs::write(
            job_dir.join("result-1.json"),
            serde_json::json!({
                "round": 1, "status": "done", "summary": "completed work",
                "files_changed": ["file.txt"], "proof": proof, "report_path": "report-1.md",
                "principles_used": ["bee-principle-red-before-green — wrote the test first"],
                "sync_ack": "skill update deferred"
            })
            .to_string(),
        )
        .unwrap();
        let mut opts = test_options(&main, false);
        opts.job_id = job_id.to_string();
        opts.cell_id = Some(cell_id.to_string());
        opts.cwd = wt;

        let outcome = auto_settle_answers_outcome(
            proof,
            Some(vec!["bee-principle-red-before-green — wrote the test first".to_string()]),
            Some("skill update deferred"),
        );
        assert_eq!(try_cap_finished_cell(&opts, cell_id, &outcome), PostflightCapResult::Capped);
        let cell: Value =
            serde_json::from_str(&std::fs::read_to_string(main.join(".bee/cells").join(format!("{cell_id}.json"))).unwrap()).unwrap();
        assert_eq!(cell["status"], "capped");
        assert_eq!(cell["trace"]["sync_ack"], "skill update deferred");
        assert_eq!(cell["trace"]["principles_used"][0]["slug"], "bee-principle-red-before-green");
    }

    #[test]
    fn auto_settle_answers_missing_are_refused_with_a_finish_command_naming_both_flags() {
        let tmp = tempfile::tempdir().unwrap();
        let cell_id = "cell-ans-2";
        let job_id = "job-ans-2";
        let (main, wt) = auto_settle_answers_fixture(tmp.path(), cell_id, job_id);
        let proof = "cargo test — green:unit — test reason";
        write_cap_test_result(&main, job_id, proof);
        let mut opts = test_options(&main, false);
        opts.job_id = job_id.to_string();
        opts.cell_id = Some(cell_id.to_string());
        opts.cwd = wt;

        let PostflightCapResult::Refused(refusal) =
            try_cap_finished_cell(&opts, cell_id, &auto_settle_answers_outcome(proof, None, None))
        else {
            panic!("expected the cap to refuse");
        };
        assert!(refusal.contains("--principle-used") && refusal.contains("--sync-ack"), "{refusal}");
        let cell: Value =
            serde_json::from_str(&std::fs::read_to_string(main.join(".bee/cells").join(format!("{cell_id}.json"))).unwrap()).unwrap();
        assert_eq!(cell["status"], "claimed");

        let command = settle_command(cell_id, job_id, "green:unit", &refusal);
        assert!(command.starts_with(&format!("bee cells finish --id {cell_id} --from-job {job_id}")), "{command}");
        assert!(command.contains("--principle-used \"<slug> — <the decision it changed>\""), "{command}");
        assert!(command.contains("--sync-ack \"<reason>\""), "{command}");
        let plain = settle_command(cell_id, job_id, "green:unit", "");
        assert!(!plain.contains("--principle-used") && !plain.contains("--sync-ack"), "{plain}");
    }

    fn settle_floor_fixture(root: &Path, cell_id: &str, role: &str) {
        std::fs::create_dir_all(root.join(".bee/cells")).unwrap();
        std::fs::create_dir_all(root.join(".bee/lanes")).unwrap();
        std::fs::write(
            root.join(".bee/lanes/feat-floor.json"),
            serde_json::json!({"feature": "feat-floor", "route": {"class": "bugfix"}}).to_string(),
        )
        .unwrap();
        std::fs::write(
            root.join(".bee/cells").join(format!("{cell_id}.json")),
            serde_json::json!({"id": cell_id, "feature": "feat-floor", "role": role, "files": ["src/lib.rs"]}).to_string(),
        )
        .unwrap();
    }

    #[test]
    fn settle_line_names_the_floor_when_a_bugfix_test_cell_proof_is_below_it() {
        let tmp = tempfile::tempdir().unwrap();
        settle_floor_fixture(tmp.path(), "cell-floor-1", "test");

        for proof_res in ["green:unit", "<green:unit>"] {
            let hint = settle_hint(tmp.path(), "cell-floor-1", "job-floor-1", proof_res, "");
            assert_eq!(
                hint,
                "settle with `bee cells finish --id cell-floor-1 --from-job job-floor-1 --proof-result green:red-first --no-mistakes`\npass green:red-first only with red-first evidence",
                "{proof_res}"
            );
        }
    }

    #[test]
    fn settle_line_is_unchanged_when_a_code_cell_proof_meets_its_floor() {
        let tmp = tempfile::tempdir().unwrap();
        settle_floor_fixture(tmp.path(), "cell-floor-2", "code");

        let hint = settle_hint(tmp.path(), "cell-floor-2", "job-floor-2", "green:unit", "");
        assert_eq!(hint, format!("settle with `{}`", settle_command("cell-floor-2", "job-floor-2", "green:unit", "")));
        assert!(!hint.contains('\n'), "{hint}");
    }

    #[test]
    fn red_or_missing_proof_or_no_commit_leaves_cell_uncapped() {
        let tmp = tempfile::tempdir().unwrap();
        let cell_id = "cell-cap-2";
        let job_id = "job-cap-2";
        let (main, wt) = setup_cap_test_fixture(tmp.path(), "feat-cap", cell_id, job_id);

        let mut opts = test_options(&main, false);
        opts.job_id = job_id.to_string();
        opts.cell_id = Some(cell_id.to_string());
        opts.cwd = wt.clone();

        write_cap_test_result(&main, job_id, "cargo test — red — test failed");
        let red_outcome = RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "completed work".to_string(),
            files_changed: vec!["file.txt".to_string()],
            proof: "cargo test — red — test failed".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }));
        assert_eq!(
            try_cap_finished_cell(&opts, cell_id, &red_outcome),
            PostflightCapResult::Uncapped
        );

        write_cap_test_result(&main, job_id, "missing separators");
        let missing_outcome = RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "completed work".to_string(),
            files_changed: vec!["file.txt".to_string()],
            proof: "missing separators".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }));
        assert_eq!(
            try_cap_finished_cell(&opts, cell_id, &missing_outcome),
            PostflightCapResult::Uncapped
        );

        let cell_no_commit = "cell-no-commit";
        let job_no_commit = "job-no-commit";
        let cell_val = serde_json::json!({
            "id": cell_no_commit,
            "feature": "feat-cap",
            "title": "job cell",
            "action": "do work",
            "verify": "cargo test",
            "lane": "tiny",
            "status": "claimed",
            "deps": [],
            "files": ["file.txt"],
            "trace": { "worker": "w-worker" },
        });
        std::fs::write(
            main.join(".bee").join("cells").join(format!("{cell_no_commit}.json")),
            serde_json::to_string(&cell_val).unwrap(),
        )
        .unwrap();
        let job_dir = main.join(".bee").join("mailbox").join(job_no_commit);
        std::fs::create_dir_all(&job_dir).unwrap();
        let job_json = serde_json::json!({
            "job_id": job_no_commit,
            "cell_id": cell_no_commit,
            "cwd": wt.to_string_lossy().to_string(),
        });
        std::fs::write(
            job_dir.join("job.json"),
            serde_json::to_string(&job_json).unwrap(),
        )
        .unwrap();
        write_cap_test_result(&main, job_no_commit, "cargo test — green:unit — ok");
        let mut opts_no_commit = test_options(&main, false);
        opts_no_commit.job_id = job_no_commit.to_string();
        opts_no_commit.cell_id = Some(cell_no_commit.to_string());
        opts_no_commit.cwd = wt;
        let no_commit_outcome = RunOutcome::Result(Box::new(MailboxResult {
            round: 1,
            status: MailboxStatus::Done,
            summary: "completed work".to_string(),
            files_changed: vec!["file.txt".to_string()],
            proof: "cargo test — green:unit — ok".to_string(),
            knowledge_used: None,
            principles_used: None,
            sync_ack: None,
            knowledge_wrong: None,
            options: vec![],
            leaning: None,
            dissent: None,
            handback: Default::default(),
            report_path: None,
            report_note: None,
            question: None,
        }));
        assert_eq!(
            try_cap_finished_cell(&opts_no_commit, cell_no_commit, &no_commit_outcome),
            PostflightCapResult::Uncapped
        );

        let cell_raw = std::fs::read_to_string(main.join(".bee").join("cells").join(format!("{cell_id}.json"))).unwrap();
        let cell_val: Value = serde_json::from_str(&cell_raw).unwrap();
        assert_eq!(cell_val["status"], "claimed");
    }

    #[test]
    fn already_capped_cell_is_not_capped_twice() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_capped_cell(main_root, "cell-1");
        let outcome = done_outcome();

        assert_eq!(
            postflight_cap_check(main_root, Some("cell-1"), &outcome),
            PostflightCapAction::Proceed
        );

        let cell_path = main_root.join(".bee").join("cells").join("cell-1.json");
        let cell_raw = std::fs::read_to_string(&cell_path).unwrap();
        let cell_val: Value = serde_json::from_str(&cell_raw).unwrap();
        assert_eq!(cell_val["status"], "capped");
        assert_eq!(cell_val["trace"]["capped_at"], "2026-09-20T14:00:00.000Z");
    }

    #[test]
    fn parse_options_question_flags() {
        let flags = [
            "--job-id", "job-1",
            "--task", "do work",
            "--question-of", "job-parent",
            "--question-round", "3",
            "--no-question",
        ];
        let opts = parse_options(&flags).expect("parse flags");
        assert_eq!(opts.question_of.as_deref(), Some("job-parent"));
        assert_eq!(opts.question_round, 3);
        assert!(!opts.allow_question);

        let default_flags = ["--job-id", "job-2", "--task", "do work"];
        let default_opts = parse_options(&default_flags).expect("parse flags");
        assert_eq!(default_opts.question_of, None);
        assert_eq!(default_opts.question_round, 0);
        assert!(default_opts.allow_question);
    }

    #[test]
    fn resolve_leader_session_precedence() {
        let map = std::collections::HashMap::from([
            ("BEE_SESSION_ID", "bee-1"),
            ("CLAUDE_CODE_SESSION_ID", "claude-1"),
            ("PI_SESSION_ID", "pi-1"),
        ]);
        assert_eq!(
            resolve_leader_session_from(|k| map.get(k).map(|s| s.to_string())),
            Some("bee-1".to_string())
        );

        let map_no_bee = std::collections::HashMap::from([
            ("BEE_SESSION_ID", "   "),
            ("CLAUDE_CODE_SESSION_ID", "claude-1"),
            ("PI_SESSION_ID", "pi-1"),
        ]);
        assert_eq!(
            resolve_leader_session_from(|k| map_no_bee.get(k).map(|s| s.to_string())),
            Some("claude-1".to_string())
        );

        let map_pi_only = std::collections::HashMap::from([
            ("PI_SESSION_ID", "pi-1"),
        ]);
        assert_eq!(
            resolve_leader_session_from(|k| map_pi_only.get(k).map(|s| s.to_string())),
            Some("pi-1".to_string())
        );

        assert_eq!(
            resolve_leader_session_from(|_| None),
            None
        );
    }

    #[test]
    fn is_broker_running_heartbeat_check() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        assert!(!is_broker_running_at(main_root, 1000));

        let sup_dir = main_root.join(".bee").join("supervisor");
        std::fs::create_dir_all(&sup_dir).unwrap();
        let hb_path = sup_dir.join("broker-heartbeat.json");

        std::fs::write(&hb_path, r#"{"ts": 950}"#).unwrap();
        assert!(is_broker_running_at(main_root, 1000));

        std::fs::write(&hb_path, r#"{"ts": 909}"#).unwrap();
        assert!(!is_broker_running_at(main_root, 1000));

        std::fs::write(&hb_path, r#"{"ts": "2026-10-03T12:00:00Z"}"#).unwrap();
        let now_epoch = chrono::DateTime::parse_from_rfc3339("2026-10-03T12:01:00Z").unwrap().timestamp();
        assert!(is_broker_running_at(main_root, now_epoch));

        let stale_epoch = chrono::DateTime::parse_from_rfc3339("2026-10-03T12:02:00Z").unwrap().timestamp();
        assert!(!is_broker_running_at(main_root, stale_epoch));
    }

    #[test]
    fn result_envelope_carries_question_and_broker_running_and_next() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.job_id = "job-question-1".to_string();

        let sup_dir = main_root.join(".bee").join("supervisor");
        std::fs::create_dir_all(&sup_dir).unwrap();
        let now_str = chrono::Utc::now().to_rfc3339();
        std::fs::write(sup_dir.join("broker-heartbeat.json"), format!(r#"{{"ts":"{now_str}"}}"#)).unwrap();

        let question_res = ExecResult {
            outcome: RunOutcome::Result(Box::new(MailboxResult {
                round: 1,
                status: MailboxStatus::Question,
                summary: "need assistance".to_string(),
                files_changed: vec!["foo.rs".to_string()],
                proof: "".to_string(),
                knowledge_used: None,
                principles_used: None,
            sync_ack: None,
                knowledge_wrong: None,
                options: vec![],
                leaning: None,
                dissent: None,
                handback: Default::default(),
                report_path: None,
                report_note: None,
                question: Some(mailbox::MailboxQuestion {
                    text: "what is the policy?".to_string(),
                    kind: "technical".to_string(),
                }),
            })),
            pane_id: None,
            closed_pane: false,
        };

        let env = result_envelope(&opts, &question_res, "herdr", None);
        assert_eq!(env.get("outcome").and_then(Value::as_str), Some("question"));
        assert_eq!(
            env.get("question").and_then(|q| q.get("text")).and_then(Value::as_str),
            Some("what is the policy?")
        );
        assert_eq!(
            env.get("question").and_then(|q| q.get("kind")).and_then(Value::as_str),
            Some("technical")
        );
        assert_eq!(env.get("broker_running").and_then(Value::as_bool), Some(true));
        assert_eq!(
            env.get("next").and_then(Value::as_str),
            Some("the broker owns the job and the final result arrives as a new job")
        );
        assert!(env.get("proof").is_none());
    }

    #[test]
    fn execute_records_question_and_session_facts_to_job_json() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, true);
        opts.job_id = "job-pane-facts".to_string();
        opts.agent = Some("agent-alpha".to_string());
        opts.seat = Some("seat-beta".to_string());
        opts.cell_id = Some("cell-gamma".to_string());
        opts.no_pane = false;
        opts.inbox_session = Some("sess-delta".to_string());
        opts.question_of = Some("job-parent".to_string());
        opts.question_round = 2;

        let res = execute_new(&opts, &PanicHerdr);
        assert!(matches!(res.outcome, RunOutcome::DryRun(_)));

        let job_json_path = mailbox::job_path(&main_root.join(".bee"), &opts.job_id);
        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(job_json_path).unwrap()).unwrap();
        assert_eq!(job_data.get("agent").and_then(Value::as_str), Some("agent-alpha"));
        assert_eq!(job_data.get("seat").and_then(Value::as_str), Some("seat-beta"));
        assert_eq!(job_data.get("cell_id").and_then(Value::as_str), Some("cell-gamma"));
        assert_eq!(job_data.get("no_pane").and_then(Value::as_bool), Some(false));
        assert_eq!(job_data.get("inbox_session").and_then(Value::as_str), Some("sess-delta"));
        assert!(job_data.get("leader_session").is_some());
        assert_eq!(job_data.get("question_of").and_then(Value::as_str), Some("job-parent"));
        assert_eq!(job_data.get("question_round").and_then(Value::as_u64), Some(2));
    }

    #[test]
    fn execute_no_pane_records_question_and_session_facts_to_job_json() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, true);
        opts.job_id = "job-nopane-facts".to_string();
        opts.agent = Some("agent-alpha".to_string());
        opts.seat = Some("seat-beta".to_string());
        opts.cell_id = Some("cell-gamma".to_string());
        opts.no_pane = true;
        opts.inbox_session = Some("sess-delta".to_string());
        opts.question_of = Some("job-parent".to_string());
        opts.question_round = 2;

        let res = execute_no_pane(&opts);
        assert!(matches!(res.outcome, RunOutcome::DryRun(_)));

        let job_json_path = mailbox::job_path(&main_root.join(".bee"), &opts.job_id);
        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(job_json_path).unwrap()).unwrap();
        assert_eq!(job_data.get("agent").and_then(Value::as_str), Some("agent-alpha"));
        assert_eq!(job_data.get("seat").and_then(Value::as_str), Some("seat-beta"));
        assert_eq!(job_data.get("cell_id").and_then(Value::as_str), Some("cell-gamma"));
        assert_eq!(job_data.get("no_pane").and_then(Value::as_bool), Some(true));
        assert_eq!(job_data.get("inbox_session").and_then(Value::as_str), Some("sess-delta"));
        assert!(job_data.get("leader_session").is_some());
        assert_eq!(job_data.get("question_of").and_then(Value::as_str), Some("job-parent"));
        assert_eq!(job_data.get("question_round").and_then(Value::as_u64), Some(2));
    }

    #[test]
    fn execute_new_and_no_pane_stamp_the_feature_and_leave_no_key_without_one() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let read = |job_id: &str| -> Value {
            let path = mailbox::job_path(&main_root.join(".bee"), job_id);
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };

        let mut opts = test_options(main_root, true);
        opts.job_id = "job-feat-pane".to_string();
        opts.feature = Some("dispatching-feature".to_string());
        execute_new(&opts, &PanicHerdr);
        assert_eq!(read("job-feat-pane").get("feature").and_then(Value::as_str), Some("dispatching-feature"));

        opts.job_id = "job-feat-nopane".to_string();
        opts.no_pane = true;
        execute_no_pane(&opts);
        assert_eq!(read("job-feat-nopane").get("feature").and_then(Value::as_str), Some("dispatching-feature"));

        let mut bare = test_options(main_root, true);
        bare.job_id = "job-feat-none".to_string();
        execute_new(&bare, &PanicHerdr);
        assert!(read("job-feat-none").get("feature").is_none());
    }

    #[test]
    fn the_job_feature_comes_from_the_flag_then_the_cell() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let cells = main_root.join(".bee").join("cells");
        std::fs::create_dir_all(&cells).unwrap();
        std::fs::write(cells.join("c-1.json"), r#"{"id":"c-1","feature":"cell-feature"}"#).unwrap();

        assert_eq!(
            resolve_job_feature(main_root, Some(" flag-feature "), Some("c-1")).as_deref(),
            Some("flag-feature")
        );
        assert_eq!(resolve_job_feature(main_root, None, Some("c-1")).as_deref(), Some("cell-feature"));
        assert_eq!(resolve_job_feature(main_root, Some("  "), Some("c-1")).as_deref(), Some("cell-feature"));
        assert_eq!(resolve_job_feature(main_root, None, Some("c-missing")), None);
        assert_eq!(resolve_job_feature(main_root, None, None), None);
    }

    #[test]
    fn parse_options_carries_the_feature_flag_into_the_options() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_string_lossy().into_owned();
        let flags = ["--task", "t", "--main-root", root.as_str(), "--feature", "flag-feature"];
        let opts = parse_options(&flags).unwrap();
        assert_eq!(opts.feature.as_deref(), Some("flag-feature"));
    }

    #[test]
    fn paseo_env_pairs_drop_agent_scope_vars() {
        let mut env = BTreeMap::new();
        env.insert("PASEO_AGENT_ID".to_string(), "caller".to_string());
        env.insert("PASEO_AGENT_CWD".to_string(), "/caller".to_string());
        env.insert("PASEO_CLI".to_string(), "/bin/paseo".to_string());
        env.insert("BEE_HERDING_JOB_ID".to_string(), "job-1".to_string());
        let pairs = paseo_env_pairs(env);
        let keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["BEE_HERDING_JOB_ID", "PASEO_CLI"]);
    }

    struct FakePaseoCli {
        calls: std::sync::Mutex<Vec<Vec<String>>>,
        caller_calls: std::sync::Mutex<Vec<Vec<String>>>,
        version: Result<String, String>,
        run: Result<String, String>,
        inspect: Result<String, String>,
        inspect_queue: std::sync::Mutex<std::collections::VecDeque<Result<String, String>>>,
        archive: Result<String, String>,
        send: Result<String, String>,
        logs: Result<String, String>,
        ls: Result<String, String>,
        on_send: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
        on_inspect: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
        workspace_create: Result<String, String>,
        workspace_ls: String,
    }

    impl FakePaseoCli {
        fn new(
            version: Result<String, String>,
            run: Result<String, String>,
            inspect: Result<String, String>,
            archive: Result<String, String>,
        ) -> Self {
            Self {
                calls: std::sync::Mutex::new(Vec::new()),
                caller_calls: std::sync::Mutex::new(Vec::new()),
                version,
                run,
                inspect,
                inspect_queue: std::sync::Mutex::new(std::collections::VecDeque::new()),
                archive,
                send: Ok("sent\n".to_string()),
                logs: Ok("logs output\n".to_string()),
                ls: Ok("[]\n".to_string()),
                on_send: None,
                on_inspect: None,
                workspace_create: Ok("{\"workspaceId\":\"wks_fake\"}".to_string()),
                workspace_ls: "[]".to_string(),
            }
        }

        fn with_workspace_create(mut self, reply: Result<String, String>) -> Self {
            self.workspace_create = reply;
            self
        }

        fn with_on_send(mut self, on_send: impl Fn() + Send + Sync + 'static) -> Self {
            self.on_send = Some(std::sync::Arc::new(on_send));
            self
        }

        fn with_on_inspect(mut self, on_inspect: impl Fn() + Send + Sync + 'static) -> Self {
            self.on_inspect = Some(std::sync::Arc::new(on_inspect));
            self
        }

        fn with_logs(mut self, logs: Result<String, String>) -> Self {
            self.logs = logs;
            self
        }

        fn with_ls(mut self, ls: Result<String, String>) -> Self {
            self.ls = ls;
            self
        }

        fn with_inspect_queue(self, queue: Vec<Result<String, String>>) -> Self {
            *self.inspect_queue.lock().unwrap() = std::collections::VecDeque::from(queue);
            self
        }
    }

    impl PaseoCli for FakePaseoCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            self.calls.lock().unwrap().push(args.to_vec());
            self.dispatch(args)
        }

        fn call_as_caller(&self, args: &[String]) -> Result<String, String> {
            self.caller_calls.lock().unwrap().push(args.to_vec());
            self.dispatch(args)
        }
    }

    impl FakePaseoCli {
        fn dispatch(&self, args: &[String]) -> Result<String, String> {
            if args.first().map(|s| s.as_str()) == Some("--version") {
                self.version.clone()
            } else if args.first().map(|s| s.as_str()) == Some("run") {
                self.run.clone()
            } else if args.first().map(|s| s.as_str()) == Some("inspect") {
                if let Some(ref cb) = self.on_inspect {
                    cb();
                }
                if let Some(res) = self.inspect_queue.lock().unwrap().pop_front() {
                    res
                } else {
                    self.inspect.clone()
                }
            } else if args.first().map(|s| s.as_str()) == Some("archive") {
                self.archive.clone()
            } else if args.first().map(|s| s.as_str()) == Some("send") {
                if let Some(ref cb) = self.on_send {
                    cb();
                }
                self.send.clone()
            } else if args.first().map(|s| s.as_str()) == Some("logs") {
                self.logs.clone()
            } else if args.first().map(|s| s.as_str()) == Some("ls") {
                self.ls.clone()
            } else if args.first().map(|s| s.as_str()) == Some("project") {
                Ok("[]".to_string())
            } else if args.first().map(|s| s.as_str()) == Some("workspace") && args.get(1).map(|s| s.as_str()) == Some("ls") {
                Ok(self.workspace_ls.clone())
            } else if args.first().map(|s| s.as_str()) == Some("workspace") {
                self.workspace_create.clone()
            } else {
                Err(format!("unexpected command: {:?}", args))
            }
        }
    }

    struct FakeWaitSource {
        status_queue: std::collections::VecDeque<Option<paseo::WaitStatus>>,
        armed_timeouts: Vec<u64>,
        cancel_count: usize,
        active: bool,
    }

    impl FakeWaitSource {
        fn new(queue: Vec<Option<paseo::WaitStatus>>) -> Self {
            Self {
                status_queue: std::collections::VecDeque::from(queue),
                armed_timeouts: Vec::new(),
                cancel_count: 0,
                active: false,
            }
        }
    }

    impl WaitSource for FakeWaitSource {
        fn arm(&mut self, timeout_secs: u64) {
            self.armed_timeouts.push(timeout_secs);
            self.active = true;
        }

        fn poll(&mut self) -> Option<paseo::WaitStatus> {
            if !self.active {
                return None;
            }
            if let Some(st) = self.status_queue.pop_front() {
                if st.is_some() {
                    self.active = false;
                }
                st
            } else {
                None
            }
        }

        fn cancel(&mut self) {
            self.cancel_count += 1;
            self.active = false;
        }
    }

    #[test]
    fn execute_paseo_happy_path_archives_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-happy\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        assert!(res.closed_pane);
        assert_eq!(res.pane_id, Some("paseo-agent-happy".to_string()));

        let calls = fake.calls.lock().unwrap();
        assert!(calls.iter().any(|c| c == &["archive", "--force", "paseo-agent-happy"]));
        let job = read_job(&mailbox::job_path(&bee_dir, &opts.job_id));
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].is_string(), "{job}");
    }

    #[test]
    fn execute_paseo_starts_the_worker_through_call_as_caller_only() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let spec = pi_spec();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-caller\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let _ = execute_paseo(&opts, &spec, &fake);

        let caller_calls = fake.caller_calls.lock().unwrap();
        assert_eq!(caller_calls.len(), 1, "exactly the run argv goes through call_as_caller: {caller_calls:?}");
        assert_eq!(caller_calls[0].first().map(String::as_str), Some("run"));

        let calls = fake.calls.lock().unwrap();
        assert!(!calls.is_empty());
        assert!(
            !calls.iter().any(|c| c.first().map(String::as_str) == Some("run")),
            "the run argv must not go through the scrubbed call: {calls:?}"
        );
    }

    #[test]
    fn execute_paseo_read_only_pi_sets_the_env_and_no_mode() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.read_only = true;
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let spec = PaseoSpec { provider: "pi".to_string(), model: None, thinking: None, mode: None, isolated_config: false };
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-ro\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        let run = fake.caller_calls.lock().unwrap().iter().find(|c| c.first().map(String::as_str) == Some("run")).cloned().expect("run call");
        assert!(run.iter().any(|a| a == "BEE_HERDING_READ_ONLY=1"), "{run:?}");
        assert!(!run.iter().any(|a| a == "--mode"), "{run:?}");
        let job: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("job.json")).unwrap()).unwrap();
        assert_eq!(job["read_only"], Value::Bool(true));
    }

    #[test]
    fn execute_paseo_read_only_refuses_a_non_pi_provider_before_spawn() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.read_only = true;
        let spec = PaseoSpec { provider: "codex".to_string(), model: None, thinking: None, mode: None, isolated_config: false };
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"x\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("FIX:") && msg.contains("provider pi or claude"), "{msg}"),
            _ => panic!("expected a refusal"),
        }
        assert!(fake.calls.lock().unwrap().is_empty());
        assert!(!mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id).exists());
    }

    #[cfg(unix)]
    fn seed_claude_guard(main_root: &Path, help: &str, settings_command: &str) {
        use std::os::unix::fs::PermissionsExt;
        let bin = main_root.join(".bee").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let bee = bin.join("bee");
        let staged = bin.join("bee.staged");
        std::fs::write(&staged, format!("#!/bin/sh\nprintf '%s\\n' 'usage: bee hook <name>' '  write-guard' '  {help}'\n")).unwrap();
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(Command::new("/bin/cp").arg(&staged).arg(&bee).status().unwrap().success());
        let claude = main_root.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        let settings = serde_json::json!({ "hooks": { "PreToolUse": [
            { "matcher": "Agent|Task", "hooks": [{ "type": "command", "command": "bee hook model-guard" }] },
            { "matcher": "Edit|Bash", "hooks": [{ "type": "command", "command": settings_command }] }
        ] } });
        std::fs::write(claude.join("settings.json"), settings.to_string()).unwrap();
    }

    #[cfg(unix)]
    fn run_read_only_claude(main_root: &Path) -> (ExecResult, Vec<Vec<String>>) {
        let mut opts = test_options(main_root, false);
        opts.read_only = true;
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
        let spec = PaseoSpec {
            provider: "claude".to_string(),
            model: Some("claude-sonnet-5-5".to_string()),
            thinking: None,
            mode: Some("bypassPermissions".to_string()),
            isolated_config: false,
        };
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-claude\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let res = execute_paseo(&opts, &spec, &fake);
        let calls = fake.caller_calls.lock().unwrap().clone();
        (res, calls)
    }

    #[cfg(unix)]
    #[test]
    fn execute_paseo_read_only_claude_spawns_with_the_env_and_configured_mode() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "worker-guard", "x/.bee/bin/bee hook worker-guard; exit 0");
        let (res, calls) = run_read_only_claude(tmp.path());
        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        let run = calls.iter().find(|c| c.first().map(String::as_str) == Some("run")).expect("run call");
        assert!(run.iter().any(|a| a == "BEE_HERDING_READ_ONLY=1"), "{run:?}");
        assert!(run.windows(2).any(|w| w[0] == "--mode" && w[1] == "bypassPermissions"), "{run:?}");
    }

    #[cfg(unix)]
    #[test]
    fn execute_paseo_read_only_claude_refuses_a_binary_without_worker_guard() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "stage-tools", "x/.bee/bin/bee hook worker-guard; exit 0");
        let (res, calls) = run_read_only_claude(tmp.path());
        match res.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("worker-guard") && msg.contains("FIX:") && msg.contains("onboard --apply"), "{msg}"),
            _ => panic!("expected a refusal"),
        }
        assert!(calls.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn execute_paseo_read_only_claude_refuses_settings_without_the_entry() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "worker-guard", "x/.bee/bin/bee hook write-guard; exit 0");
        let (res, calls) = run_read_only_claude(tmp.path());
        match res.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("settings.json") && msg.contains("FIX:") && msg.contains("onboard --apply"), "{msg}"),
            _ => panic!("expected a refusal"),
        }
        assert!(calls.is_empty());
    }

    struct FakeClaudeCli {
        spawns: std::sync::Mutex<Vec<(Vec<String>, PathBuf, BTreeMap<String, String>)>>,
        calls: std::sync::Mutex<Vec<Vec<String>>>,
        spawn_reply: Result<String, String>,
        agents_last: Result<String, String>,
    }

    impl FakeClaudeCli {
        fn listing(state: &str, status: &str) -> Result<String, String> {
            Ok(format!(
                r#"[{{"id":"sess1","name":"bee-run-job-1","cwd":"/elsewhere","state":"{state}","status":"{status}"}}]"#
            ))
        }

        fn new(agents: Result<String, String>) -> Self {
            Self {
                spawns: std::sync::Mutex::new(Vec::new()),
                calls: std::sync::Mutex::new(Vec::new()),
                spawn_reply: Ok("backgrounded · sess1 · bee-run-job-1\n".to_string()),
                agents_last: agents,
            }
        }

        fn stops(&self) -> Vec<Vec<String>> {
            self.calls.lock().unwrap().iter().filter(|c| c[0] == "stop").cloned().collect()
        }
    }

    impl ClaudeCli for FakeClaudeCli {
        fn spawn(&self, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> Result<String, String> {
            self.spawns.lock().unwrap().push((args.to_vec(), cwd.to_path_buf(), env.clone()));
            self.spawn_reply.clone()
        }

        fn call(&self, args: &[String]) -> Result<String, String> {
            self.calls.lock().unwrap().push(args.to_vec());
            match args[0].as_str() {
                "agents" => self.agents_last.clone(),
                "stop" => Ok("stopped sess1\n".to_string()),
                other => Err(format!("unexpected claude command {other}")),
            }
        }
    }

    fn claude_session_spec() -> ClaudeSessionSpec {
        ClaudeSessionSpec { model: "haiku".to_string(), effort: None }
    }

    fn seed_done_result(main_root: &Path, job_id: &str) {
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"gathered","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();
    }

    fn run_claude_session(opts: &Options, fake: &FakeClaudeCli) -> ExecResult {
        execute_claude_session_paced(opts, &claude_session_spec(), fake, Duration::from_millis(1), 1)
    }

    #[test]
    fn claude_session_happy_path_returns_the_mailbox_result_and_stops_the_session() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.cell_id = Some("cssd-1".to_string());
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = run_claude_session(&opts, &fake);

        match &res.outcome {
            RunOutcome::Result(r) => assert_eq!(r.summary, "gathered"),
            other => panic!("expected a result, got {other:?}"),
        }
        assert_eq!(res.pane_id.as_deref(), Some("sess1"));
        assert!(res.closed_pane);
        let spawns = fake.spawns.lock().unwrap();
        assert_eq!(spawns.len(), 1);
        let (argv, cwd, _) = &spawns[0];
        assert_eq!(argv[0], "--bg");
        assert!(argv.windows(2).any(|w| w[0] == "--model" && w[1] == "haiku"), "{argv:?}");
        assert!(argv.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "bypassPermissions"), "{argv:?}");
        assert!(argv.windows(2).any(|w| w[0] == "--name" && w[1].starts_with("bee-cssd-1-")), "{argv:?}");
        let settings = argv.windows(2).find(|w| w[0] == "--settings").map(|w| w[1].clone()).unwrap();
        let settings: Value = serde_json::from_str(&settings).unwrap();
        assert_eq!(settings["worktree"]["bgIsolation"], "none");
        assert_eq!(settings["env"]["BEE_HERDING_JOB_ID"], "job-1");
        assert_eq!(cwd, &opts.cwd);
        assert_eq!(fake.stops(), vec![vec!["stop".to_string(), "sess1".to_string()]]);

        let job = read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id));
        assert_eq!(job["transport"], "claude-session");
        assert_eq!(job["session_id"], "sess1");
        assert_eq!(job["steer_to"], "bee-run-job-1");

        let envelope = result_envelope(&opts, &res, "claude-session", None);
        assert_eq!(envelope["outcome"], "done");
        assert_eq!(envelope["summary"], "gathered");
        assert_eq!(envelope["session_id"], "sess1");
        assert_eq!(envelope["steer_to"], "bee-run-job-1");
    }

    fn limits_options(main_root: &Path) -> Options {
        let mut opts = test_options(main_root, false);
        opts.ceiling_secs = 5_400;
        opts.idle_timeout_secs = 420;
        opts
    }

    fn assert_brief_names_run_limits(main_root: &Path, job_id: &str) {
        let brief = std::fs::read_to_string(mailbox::brief_path(&main_root.join(".bee"), job_id, 1)).unwrap();
        let block = brief.split("# Time\n\n").nth(1).expect("brief-1.txt has no # Time block");
        let block = block.split("\n\n").next().unwrap();
        assert!(block.contains("limit for this round: 90 minutes"), "ceiling missing: {block}");
        assert!(block.contains("Idle limit: 7 minutes"), "idle timeout missing: {block}");
        assert!(!block.contains("360 minutes") && !block.contains("15 minutes") && !block.contains("60 minutes"), "{block}");
    }

    #[test]
    fn herdr_pane_brief_file_names_the_runs_ceiling_and_idle_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = limits_options(tmp.path());
        seed_done_result(tmp.path(), &opts.job_id);
        let res = execute(&opts, &FakeHerdr::new());
        assert!(matches!(res.outcome, RunOutcome::Result(_)), "{:?}", res.outcome);
        assert_brief_names_run_limits(tmp.path(), &opts.job_id);
    }

    #[test]
    fn claude_session_brief_file_names_the_runs_ceiling_and_idle_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = limits_options(tmp.path());
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));
        let res = run_claude_session(&opts, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)), "{:?}", res.outcome);
        assert_brief_names_run_limits(tmp.path(), &opts.job_id);
    }

    #[test]
    fn paseo_brief_file_names_the_runs_ceiling_and_idle_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = limits_options(tmp.path());
        seed_done_result(tmp.path(), &opts.job_id);
        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };
        let res = execute_paseo(&opts, &spec, &paseo_session_fake());
        assert!(matches!(res.outcome, RunOutcome::Result(_)), "{:?}", res.outcome);
        assert_brief_names_run_limits(tmp.path(), &opts.job_id);
    }

    #[test]
    fn claude_session_effort_rides_the_spawn_argv() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));
        let session = ClaudeSessionSpec { model: "fable".to_string(), effort: Some("xhigh".to_string()) };

        let _ = execute_claude_session_paced(&opts, &session, &fake, Duration::from_millis(1), 1);

        let spawns = fake.spawns.lock().unwrap();
        assert!(spawns[0].0.windows(2).any(|w| w[0] == "--effort" && w[1] == "xhigh"), "{:?}", spawns[0].0);
    }

    #[test]
    fn claude_session_idle_twice_with_no_result_times_out_and_stops_the_session() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("idle", "idle"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::TimedOutIdle(_)), "{:?}", res.outcome);
        assert_eq!(fake.stops().len(), 1);
    }

    #[test]
    fn claude_session_spawn_output_without_a_backgrounded_line_fails_naming_the_output() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let mut fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));
        fake.spawn_reply = Ok("error: unknown model\n".to_string());

        let res = run_claude_session(&opts, &fake);

        match res.outcome {
            RunOutcome::SpawnFailed(msg) => assert!(msg.contains("unknown model") && msg.contains("FIX:"), "{msg}"),
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(fake.stops().is_empty());
    }

    #[test]
    fn claude_session_that_leaves_the_agents_list_is_reported_died_without_a_stop() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeClaudeCli::new(Ok("[]".to_string()));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::Died { .. }), "{:?}", res.outcome);
        assert!(fake.stops().is_empty());
    }

    #[test]
    fn claude_session_in_failed_state_is_reported_died() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("failed", "idle"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::Died { .. }), "{:?}", res.outcome);
    }

    #[test]
    fn claude_session_past_the_ceiling_is_stopped_and_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.ceiling_secs = 0;
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::TimedOutCeiling), "{:?}", res.outcome);
        assert_eq!(fake.stops().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn claude_session_read_only_sets_the_env_for_the_session() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "worker-guard", "x/.bee/bin/bee hook worker-guard; exit 0");
        let mut opts = test_options(tmp.path(), false);
        opts.read_only = true;
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        let spawns = fake.spawns.lock().unwrap();
        assert_eq!(spawns[0].2.get("BEE_HERDING_READ_ONLY").map(String::as_str), Some("1"));
        assert_eq!(spawns[0].2.get("BEE_HERDING_WORKER").map(String::as_str), Some("1"));
        let settings = spawns[0].0.windows(2).find(|w| w[0] == "--settings").map(|w| w[1].clone()).unwrap();
        let settings: Value = serde_json::from_str(&settings).unwrap();
        assert_eq!(settings["env"]["BEE_HERDING_READ_ONLY"], "1");
    }

    const THIN_KEYS: [&str; 4] = [
        "CLAUDE_CODE_DISABLE_CLAUDE_MDS",
        "CLAUDE_CODE_DISABLE_AUTO_MEMORY",
        "ENABLE_CLAUDEAI_MCP_SERVERS",
        "CLAUDE_CODE_DISABLE_BUNDLED_SKILLS",
    ];

    fn paseo_run_argv_with_config(provider: &str, switch: Option<bool>, agent_env: Value) -> Vec<String> {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.agent = Some("w".to_string());
        seed_done_result(tmp.path(), &opts.job_id);
        let mut cfg = serde_json::json!({"herding": {"agents": {"w": {"env": agent_env}}}});
        if let Some(on) = switch {
            cfg["dispatch"] = serde_json::json!({"thin_peer_boot": on});
        }
        std::fs::write(tmp.path().join(".bee").join("config.json"), cfg.to_string()).unwrap_or_else(|_| {
            std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
            std::fs::write(tmp.path().join(".bee").join("config.json"), cfg.to_string()).unwrap();
        });
        let spec = PaseoSpec {
            provider: provider.to_string(),
            model: Some("m".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"a\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let _ = execute_paseo(&opts, &spec, &fake);
        run_call(&fake).expect("run call")
    }

    fn env_pairs(argv: &[String]) -> Vec<String> {
        argv.windows(2).filter(|w| w[0] == "--env").map(|w| w[1].clone()).collect()
    }

    #[test]
    fn thin_peer_switch_on_gives_a_paseo_claude_agent_the_four_env_pairs() {
        let argv = paseo_run_argv_with_config("claude", Some(true), serde_json::json!({}));
        let pairs = env_pairs(&argv);
        for (k, v) in THIN_PEER_CLAUDE_ENV {
            assert!(pairs.contains(&format!("{k}={v}")), "{k} missing: {pairs:?}");
        }
    }

    #[test]
    fn thin_peer_switch_on_leaves_a_pi_agent_unchanged() {
        let on = env_pairs(&paseo_run_argv_with_config("pi", Some(true), serde_json::json!({})));
        let off = env_pairs(&paseo_run_argv_with_config("pi", None, serde_json::json!({})));
        assert_eq!(on, off);
        assert!(!on.iter().any(|p| THIN_KEYS.iter().any(|k| p.starts_with(&format!("{k}=")))), "{on:?}");
    }

    #[test]
    fn thin_peer_switch_false_leaves_a_claude_agent_unchanged() {
        let pairs = env_pairs(&paseo_run_argv_with_config("claude", Some(false), serde_json::json!({})));
        assert!(!pairs.iter().any(|p| THIN_KEYS.iter().any(|k| p.starts_with(&format!("{k}=")))), "{pairs:?}");
    }

    #[test]
    fn thin_peer_switch_absent_gives_a_paseo_claude_agent_the_four_env_pairs() {
        let pairs = env_pairs(&paseo_run_argv_with_config("claude", None, serde_json::json!({})));
        for (k, v) in THIN_PEER_CLAUDE_ENV {
            assert!(pairs.contains(&format!("{k}={v}")), "{k} missing: {pairs:?}");
        }
    }

    #[test]
    fn thin_peer_per_agent_env_value_wins_over_the_default() {
        let argv = paseo_run_argv_with_config(
            "claude",
            Some(true),
            serde_json::json!({"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "0"}),
        );
        let pairs = env_pairs(&argv);
        assert!(pairs.contains(&"CLAUDE_CODE_DISABLE_AUTO_MEMORY=0".to_string()), "{pairs:?}");
        assert!(!pairs.contains(&"CLAUDE_CODE_DISABLE_AUTO_MEMORY=1".to_string()), "{pairs:?}");
        assert!(pairs.contains(&"CLAUDE_CODE_DISABLE_CLAUDE_MDS=1".to_string()), "{pairs:?}");
    }

    #[test]
    fn thin_peer_env_covers_claude_commands_only_and_keeps_the_per_agent_value() {
        let on = serde_json::json!({"dispatch": {"thin_peer_boot": true}});
        let mut agent: BTreeMap<String, String> = BTreeMap::new();
        agent.insert("ENABLE_CLAUDEAI_MCP_SERVERS".to_string(), "true".to_string());
        assert!(is_claude_command("claude") && is_claude_command("/usr/bin/claude"));
        assert!(!is_claude_command("pi") && !is_claude_command("codex"));
        let merged = thin_peer_env(&on, true, &agent);
        assert_eq!(merged.get("ENABLE_CLAUDEAI_MCP_SERVERS").map(String::as_str), Some("true"));
        assert_eq!(merged.get("CLAUDE_CODE_DISABLE_BUNDLED_SKILLS").map(String::as_str), Some("1"));
        assert_eq!(thin_peer_env(&on, false, &agent), agent);
        let off = serde_json::json!({"dispatch": {"thin_peer_boot": false}});
        assert_eq!(thin_peer_env(&off, true, &agent), agent);
        let absent = thin_peer_env(&serde_json::json!({}), true, &agent);
        assert_eq!(absent, merged);
        assert_eq!(thin_peer_env(&serde_json::json!({}), false, &agent), agent);
    }

    #[test]
    fn claude_session_switch_on_sets_the_four_env_vars_for_the_session() {
        let _env = crate::hooks::UnherdedEnv::new();
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee").join("config.json"), r#"{"dispatch":{"thin_peer_boot":true}}"#).unwrap();
        let opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        let spawns = fake.spawns.lock().unwrap();
        for (k, v) in THIN_PEER_CLAUDE_ENV {
            assert_eq!(spawns[0].2.get(k).map(String::as_str), Some(v), "{k}");
        }
    }

    #[test]
    fn thin_peer_claude_session_env_follows_the_default_and_an_explicit_false() {
        let _env = crate::hooks::UnherdedEnv::new();
        for (config, thin) in [(None, true), (Some(r#"{"dispatch":{"thin_peer_boot":false}}"#), false)] {
            let tmp = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
            if let Some(c) = config {
                std::fs::write(tmp.path().join(".bee").join("config.json"), c).unwrap();
            }
            let opts = test_options(tmp.path(), false);
            seed_done_result(tmp.path(), &opts.job_id);
            let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

            let res = run_claude_session(&opts, &fake);

            assert!(matches!(res.outcome, RunOutcome::Result(_)));
            let spawns = fake.spawns.lock().unwrap();
            for (k, v) in THIN_PEER_CLAUDE_ENV {
                assert_eq!(spawns[0].2.get(k).map(String::as_str), thin.then_some(v), "{k}");
            }
        }
    }

    #[test]
    fn thin_worker_listings_off_env_list_holds_the_slash_command_budget() {
        assert!(THIN_PEER_CLAUDE_ENV.contains(&("SLASH_COMMAND_TOOL_CHAR_BUDGET", "1")));
        let on = serde_json::json!({"dispatch": {"thin_peer_boot": true}});
        let off = serde_json::json!({"dispatch": {"thin_peer_boot": false}});
        let thin = thin_peer_env(&on, true, &BTreeMap::new());
        assert_eq!(thin.get("SLASH_COMMAND_TOOL_CHAR_BUDGET").map(String::as_str), Some("1"));
        assert!(!thin_peer_env(&off, true, &BTreeMap::new()).contains_key("SLASH_COMMAND_TOOL_CHAR_BUDGET"));
        assert!(!thin_peer_env(&on, false, &BTreeMap::new()).contains_key("SLASH_COMMAND_TOOL_CHAR_BUDGET"));
    }

    #[test]
    fn thin_worker_listings_off_claude_session_argv_follows_the_thin_switch() {
        let _env = crate::hooks::UnherdedEnv::new();
        for (config, thin) in [(None, true), (Some(r#"{"dispatch":{"thin_peer_boot":false}}"#), false)] {
            let tmp = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
            if let Some(c) = config {
                std::fs::write(tmp.path().join(".bee").join("config.json"), c).unwrap();
            }
            let opts = test_options(tmp.path(), false);
            seed_done_result(tmp.path(), &opts.job_id);
            let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

            let res = run_claude_session(&opts, &fake);

            assert!(matches!(res.outcome, RunOutcome::Result(_)));
            let spawns = fake.spawns.lock().unwrap();
            let argv = &spawns[0].0;
            let at = argv.iter().position(|a| a == "--disable-slash-commands");
            assert_eq!(at.is_some(), thin, "{argv:?}");
            assert_eq!(argv.iter().any(|a| a == "--disallowedTools"), thin, "{argv:?}");
            if let Some(at) = at {
                assert_eq!(argv[at + 1], "--disallowedTools");
                assert_eq!(argv[at + 2], "Agent");
                assert!(!argv.last().unwrap().starts_with("--"));
            }
        }
    }

    #[test]
    fn thin_worker_listings_off_built_in_claude_pane_argv_follows_the_thin_switch() {
        for (config, thin) in [(None, true), (Some(r#"{"dispatch":{"thin_peer_boot":false}}"#), false)] {
            let tmp = tempfile::tempdir().unwrap();
            let main_root = tmp.path();
            std::fs::create_dir_all(main_root.join(".bee")).unwrap();
            if let Some(c) = config {
                std::fs::write(main_root.join(".bee").join("config.json"), c).unwrap();
            }
            let mut opts = test_options(main_root, false);
            opts.agent = Some("claude-sonnet".to_string());
            seeded_result_dir(&main_root.join(".bee"), &opts.job_id);
            let fake = FakeHerdr::new();

            let result = execute(&opts, &fake);

            assert!(matches!(result.outcome, RunOutcome::Result(_)), "got {:?}", result.outcome);
            assert_eq!(fake.started_kind.borrow().as_deref(), Some("claude"));
            let args = fake.started_args.borrow().clone().unwrap();
            let flags: Vec<String> = ["--disable-slash-commands", "--disallowedTools", "Agent"].iter().map(|s| s.to_string()).collect();
            if thin {
                assert!(args.ends_with(&flags), "{args:?}");
            } else {
                for f in &flags {
                    assert!(!args.contains(f), "{args:?}");
                }
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn claude_session_read_only_refuses_before_spawn_without_the_worker_guard() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "stage-tools", "x/.bee/bin/bee hook worker-guard; exit 0");
        let mut opts = test_options(tmp.path(), false);
        opts.read_only = true;
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = run_claude_session(&opts, &fake);

        assert!(matches!(res.outcome, RunOutcome::SpawnFailed(_)));
        assert!(fake.spawns.lock().unwrap().is_empty());
    }

    #[test]
    fn claude_session_options_parse_model_and_effort() {
        let opts = parse_options(&["--task", "t", "--main-root", "/tmp", "--session-model", "haiku", "--session-effort", "high"]).unwrap();
        assert_eq!(
            opts.claude_session,
            Some(ClaudeSessionSpec { model: "haiku".to_string(), effort: Some("high".to_string()) })
        );
        assert!(parse_options(&["--task", "t", "--main-root", "/tmp"]).unwrap().claude_session.is_none());
    }

    #[test]
    fn claude_session_options_refuse_conflicting_flags() {
        for extra in [vec!["--agent", "w"], vec!["--no-pane"], vec!["--continue", "job-1"]] {
            let mut flags = vec!["--task", "t", "--main-root", "/tmp", "--session-model", "haiku"];
            flags.extend(extra);
            let err = parse_options(&flags).unwrap_err();
            assert!(err.contains("--session-model"), "{err}");
        }
        let err = parse_options(&["--task", "t", "--main-root", "/tmp", "--session-model", "haiku", "--session-effort", "huge"]).unwrap_err();
        assert!(err.contains("huge"), "{err}");
        let err = parse_options(&["--task", "t", "--main-root", "/tmp", "--session-effort", "high"]).unwrap_err();
        assert!(err.contains("--session-model"), "{err}");
    }

    fn paseo_claude_run_with_listing(listing: String) -> Value {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let spec = PaseoSpec {
            provider: "claude".to_string(),
            model: Some("claude-sonnet-5-5".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };
        let paseo_fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-claude\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let cwd_json = serde_json::to_string(&opts.cwd.display().to_string()).unwrap();
        let claude_fake = FakeClaudeCli::new(Ok(listing.replace("CWD", &cwd_json[1..cwd_json.len() - 1])));
        let _ = execute_paseo_steered(&opts, &spec, &paseo_fake, Some(&claude_fake));
        read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id))
    }

    fn paseo_session_fake() -> FakePaseoCli {
        FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-session\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
    }

    fn inside_paseo_session_run(
        opts: &mut Options,
        session: &ClaudeSessionSpec,
        paseo_fake: &FakePaseoCli,
        claude_fake: &FakeClaudeCli,
    ) -> ExecResult {
        opts.claude_session = Some(session.clone());
        paseo::set_inside_paseo_for_test(true);
        let res = execute_session_model(opts, session, claude_fake, paseo_fake);
        paseo::set_inside_paseo_for_test(false);
        res
    }

    #[test]
    fn session_model_inside_paseo_starts_the_session_with_paseo_run_and_never_spawns_claude() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.cell_id = Some("cssd-1".to_string());
        seed_done_result(tmp.path(), &opts.job_id);
        let session = ClaudeSessionSpec { model: "opus".to_string(), effort: Some("high".to_string()) };
        let paseo_fake = paseo_session_fake();
        let claude_fake = FakeClaudeCli::new(Ok("[]".to_string()));

        let res = inside_paseo_session_run(&mut opts, &session, &paseo_fake, &claude_fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)), "{:?}", res.outcome);
        assert_eq!(res.pane_id.as_deref(), Some("paseo-agent-session"));
        let argv = run_call(&paseo_fake).expect("paseo run called");
        assert!(argv.windows(2).any(|w| w[0] == "--provider" && w[1] == "claude/opus"), "{argv:?}");
        assert!(argv.windows(2).any(|w| w[0] == "--thinking" && w[1] == "high"), "{argv:?}");
        assert!(argv.windows(2).any(|w| w[0] == "--mode" && w[1] == "bypassPermissions"), "{argv:?}");
        let title = cs::session_name(Some("cssd-1"), None, &opts.job_id);
        assert_eq!(title, "bee-cssd-1-job-1");
        assert!(argv.windows(2).any(|w| w[0] == "--title" && w[1] == title), "{argv:?}");
        assert!(claude_fake.spawns.lock().unwrap().is_empty());
    }

    #[test]
    fn session_model_inside_paseo_without_effort_passes_no_thinking_and_titles_by_seat() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.seat = Some("advisor".to_string());
        seed_done_result(tmp.path(), &opts.job_id);
        let session = ClaudeSessionSpec { model: "haiku".to_string(), effort: None };
        let paseo_fake = paseo_session_fake();
        let claude_fake = FakeClaudeCli::new(Ok("[]".to_string()));

        let _ = inside_paseo_session_run(&mut opts, &session, &paseo_fake, &claude_fake);

        let argv = run_call(&paseo_fake).expect("paseo run called");
        assert!(!argv.iter().any(|a| a == "--thinking"), "{argv:?}");
        assert!(argv.windows(2).any(|w| w[0] == "--title" && w[1] == "bee-advisor-job-1"), "{argv:?}");
    }

    #[test]
    fn session_model_inside_paseo_job_record_carries_transport_paseo_with_model_and_effort() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let session = ClaudeSessionSpec { model: "opus".to_string(), effort: Some("high".to_string()) };

        let _ = inside_paseo_session_run(
            &mut opts,
            &session,
            &paseo_session_fake(),
            &FakeClaudeCli::new(Ok("[]".to_string())),
        );

        let job = read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id));
        assert_eq!(job["transport"], "paseo");
        assert_eq!(job["session_model"], "opus");
        assert_eq!(job["session_effort"], "high");
        assert_eq!(job["paseo_agent_id"], "paseo-agent-session");
    }

    #[cfg(unix)]
    #[test]
    fn session_model_inside_paseo_read_only_refuses_before_spawn_without_the_worker_guard() {
        let tmp = tempfile::tempdir().unwrap();
        seed_claude_guard(tmp.path(), "stage-tools", "x/.bee/bin/bee hook worker-guard; exit 0");
        let mut opts = test_options(tmp.path(), false);
        opts.read_only = true;
        let session = ClaudeSessionSpec { model: "opus".to_string(), effort: None };
        let paseo_fake = paseo_session_fake();
        let claude_fake = FakeClaudeCli::new(Ok("[]".to_string()));

        let res = inside_paseo_session_run(&mut opts, &session, &paseo_fake, &claude_fake);

        assert!(matches!(res.outcome, RunOutcome::SpawnFailed(_)), "{:?}", res.outcome);
        assert!(run_call(&paseo_fake).is_none());
        assert!(claude_fake.spawns.lock().unwrap().is_empty());
    }

    #[test]
    fn session_model_outside_paseo_keeps_the_claude_bg_path_and_makes_no_paseo_call() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let paseo_fake = paseo_session_fake();
        let claude_fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));

        let res = execute_session_model(&opts, &claude_session_spec(), &claude_fake, &paseo_fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)), "{:?}", res.outcome);
        assert_eq!(claude_fake.spawns.lock().unwrap().len(), 1);
        assert!(paseo_fake.calls.lock().unwrap().is_empty());
        assert!(paseo_fake.caller_calls.lock().unwrap().is_empty());
        let job = read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id));
        assert_eq!(job["transport"], "claude-session");
    }

    fn observed_model_mismatches(configured: &str, observed: &str) -> bool {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(mailbox::job_path(&bee_dir, "job-1"), "{}").unwrap();
        let spec = PaseoSpec {
            provider: "claude".to_string(),
            model: Some(configured.to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };
        let info = paseo::PaseoInspect {
            model: Some(observed.to_string()),
            thinking: None,
            mode: None,
            ..Default::default()
        };
        record_observed_model(&bee_dir, "job-1", "agent-1", &info, Some(&spec))
    }

    #[test]
    fn claude_family_alias_matches_the_observed_versioned_model_id() {
        assert!(!observed_model_mismatches("opus", "claude-opus-5-5"));
        assert!(!observed_model_mismatches("opus[1m]", "claude-opus-5-5[1m]"));
        assert!(!observed_model_mismatches("fable", "claude-fable-5-1"));
        assert!(observed_model_mismatches("sonnet", "claude-opus-5-5"));
        assert!(observed_model_mismatches("opus[1m]", "claude-opus-5-5"));
        assert!(observed_model_mismatches("opus", "claude-opusx-5-5"));
    }

    #[test]
    fn claude_session_paseo_claude_run_records_the_one_matching_session_as_steer_to() {
        let job = paseo_claude_run_with_listing(
            r#"[{"id":"c1","name":"paseo-worker","cwd":"CWD","state":"working","status":"busy","startedAt":"2999-01-01T00:00:00Z"},
                {"id":"c2","name":"old","cwd":"CWD","state":"idle","status":"idle","startedAt":"2000-01-01T00:00:00Z"}]"#
                .to_string(),
        );
        assert_eq!(job["steer_to"], "paseo-worker");
    }

    #[test]
    fn claude_session_paseo_claude_run_omits_steer_to_when_several_sessions_match() {
        let job = paseo_claude_run_with_listing(
            r#"[{"id":"c1","name":"a","cwd":"CWD","startedAt":"2999-01-01T00:00:00Z"},
                {"id":"c2","name":"b","cwd":"CWD","startedAt":"2999-01-01T00:00:01Z"}]"#
                .to_string(),
        );
        assert!(job.get("steer_to").is_none(), "{job}");
    }

    #[test]
    fn claude_session_paseo_claude_run_omits_steer_to_when_none_match() {
        let job = paseo_claude_run_with_listing("[]".to_string());
        assert!(job.get("steer_to").is_none(), "{job}");
    }

    #[test]
    fn execute_paseo_question_result_keeps_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"question","summary":"need help","files_changed":[],"proof":"n/a","question":{"text":"what?","kind":"technical"}}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-q\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(ref r) if r.status == MailboxStatus::Question));
        assert!(!res.closed_pane);
        assert_eq!(res.pane_id, Some("paseo-agent-q".to_string()));

        let calls = fake.calls.lock().unwrap();
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("archive")));
    }

    #[test]
    fn execute_paseo_failed_result_keeps_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            "not a valid json",
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-fail\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Malformed { .. }));
        assert!(!res.closed_pane);
        assert_eq!(res.pane_id, Some("paseo-agent-fail".to_string()));

        let calls = fake.calls.lock().unwrap();
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("archive")));
    }

    #[test]
    fn execute_paseo_own_paseo_agent_id_is_never_archived() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"my-own-agent-id\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let _env = crate::hooks::herding_env_lock();
        unsafe { std::env::set_var("PASEO_AGENT_ID", "my-own-agent-id") };
        let res = execute_paseo(&opts, &spec, &fake);
        unsafe { std::env::remove_var("PASEO_AGENT_ID") };

        assert!(matches!(res.outcome, RunOutcome::Result(_)));
        assert!(!res.closed_pane);
        assert_eq!(res.pane_id, Some("my-own-agent-id".to_string()));

        let calls = fake.calls.lock().unwrap();
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("archive")));
    }

    #[test]
    fn execute_paseo_old_version_refuses_before_run() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.6.1\n".to_string()),
            Ok("{\"agentId\":\"agent-1\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("FIX:"));
                assert!(msg.contains("0.12.0"));
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], vec!["--version"]);
    }

    #[test]
    fn execute_paseo_failed_run_refuses_with_fix() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("daemon unreachable".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_ls(Err("daemon unreachable".to_string()));

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("FIX: start the daemon with paseo daemon start (npm @getpaseo/cli 0.12.0+)"));
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);
    }

    #[test]
    fn execute_paseo_failed_run_on_a_live_daemon_names_the_agent_config_fix() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("provider not configured".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_ls(Ok("[]\n".to_string()));

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(!msg.contains("FIX: start the daemon"), "{msg}");
                assert!(msg.contains("provider") && msg.contains("model"), "{msg}");
                assert!(msg.contains("herding"), "{msg}");
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);
        assert!(fake.calls.lock().unwrap().iter().any(|c| c[0] == "ls"), "the daemon probe must run");
    }

    fn pi_spec() -> PaseoSpec {
        PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        }
    }

    fn failing_run_cli() -> FakePaseoCli {
        FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("stop here".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
    }

    fn run_call(fake: &FakePaseoCli) -> Option<Vec<String>> {
        fake.caller_calls.lock().unwrap().iter().find(|c| c.first().map(String::as_str) == Some("run")).cloned()
    }

    fn workspace_flag(argv: &[String]) -> Option<String> {
        argv.iter().position(|a| a == "--workspace").map(|i| argv[i + 1].clone())
    }

    #[test]
    fn execute_paseo_passes_the_recorded_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        std::fs::create_dir_all(&opts.cwd).unwrap();
        crate::verbs::workspace_store::register_workspace(
            main_root,
            crate::verbs::workspace_store::RegisterSpec {
                id: "wt-rec",
                kind: "worktree",
                root: &opts.cwd.to_string_lossy(),
                branch: None,
                base_sha: None,
            },
            "2026-10-15T00:00:00.000Z",
        )
        .unwrap();
        crate::verbs::workspace_store::set_paseo_workspace_id(main_root, "wt-rec", "wks_rec").unwrap();
        let mut fake = failing_run_cli();
        fake.workspace_ls = "[{\"workspaceId\":\"wks_rec\"}]".to_string();
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        let argv = run_call(&fake).expect("run called");
        assert_eq!(workspace_flag(&argv).as_deref(), Some("wks_rec"));
        assert!(!fake.calls.lock().unwrap().iter().any(|c| c.get(1).map(String::as_str) == Some("create") || c[0] == "project"));
    }

    fn stale_recorded_workspace(main_root: &Path) -> (Options, FakePaseoCli) {
        let opts = test_options(main_root, false);
        std::fs::create_dir_all(&opts.cwd).unwrap();
        crate::verbs::workspace_store::register_workspace(
            main_root,
            crate::verbs::workspace_store::RegisterSpec {
                id: "wt-rec",
                kind: "worktree",
                root: &opts.cwd.to_string_lossy(),
                branch: None,
                base_sha: None,
            },
            "2026-10-15T00:00:00.000Z",
        )
        .unwrap();
        crate::verbs::workspace_store::set_paseo_workspace_id(main_root, "wt-rec", "wks_archived").unwrap();
        (opts, failing_run_cli())
    }

    #[test]
    fn execute_paseo_outside_paseo_drops_a_recorded_workspace_that_is_not_active() {
        let tmp = tempfile::tempdir().unwrap();
        let (opts, fake) = stale_recorded_workspace(tmp.path());
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        assert_eq!(workspace_flag(&run_call(&fake).expect("run called")), None);
    }

    #[test]
    fn execute_paseo_outside_paseo_keeps_the_recorded_workspace_when_the_list_is_not_readable() {
        let tmp = tempfile::tempdir().unwrap();
        let (opts, mut fake) = stale_recorded_workspace(tmp.path());
        fake.workspace_ls = "not a workspace list".to_string();
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        assert_eq!(workspace_flag(&run_call(&fake).expect("run called")).as_deref(), Some("wks_archived"));
    }

    #[test]
    fn execute_paseo_inside_paseo_starts_the_worker_in_a_new_workspace_when_the_recorded_one_is_archived() {
        let tmp = tempfile::tempdir().unwrap();
        let (opts, fake) = stale_recorded_workspace(tmp.path());
        paseo::set_inside_paseo_for_test(true);
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        paseo::set_inside_paseo_for_test(false);
        assert_eq!(workspace_flag(&run_call(&fake).expect("run called")).as_deref(), Some("wks_fake"));
    }

    #[test]
    fn execute_paseo_inside_paseo_ensures_a_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        std::fs::create_dir_all(&opts.cwd).unwrap();
        let fake = failing_run_cli();
        paseo::set_inside_paseo_for_test(true);
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        paseo::set_inside_paseo_for_test(false);
        let argv = run_call(&fake).expect("run called");
        assert_eq!(workspace_flag(&argv).as_deref(), Some("wks_fake"));
    }

    #[test]
    fn execute_paseo_inside_paseo_refuses_when_no_workspace_can_be_made() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        std::fs::create_dir_all(&opts.cwd).unwrap();
        let fake = failing_run_cli()
            .with_workspace_create(Err("{\"error\":{\"message\":\"daemon down\"}}".to_string()));
        paseo::set_inside_paseo_for_test(true);
        let res = execute_paseo(&opts, &pi_spec(), &fake);
        paseo::set_inside_paseo_for_test(false);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("daemon down"), "{msg}");
                assert!(msg.contains("FIX: paseo workspace create --path"), "{msg}");
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(run_call(&fake).is_none());
    }

    #[test]
    fn execute_paseo_outside_paseo_keeps_the_argv_without_workspace() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let fake = failing_run_cli();
        let _ = execute_paseo(&opts, &pi_spec(), &fake);
        let argv = run_call(&fake).expect("run called");
        assert!(workspace_flag(&argv).is_none());
        assert!(!fake.calls.lock().unwrap().iter().any(|c| c[0] == "workspace" || c[0] == "project"));
    }

    #[test]
    fn execute_paseo_job_json_carries_transport_and_paseo_agent_id() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-job-test\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let job_file_path = mailbox::job_path(&bee_dir, &opts.job_id);
        let job_val: Value = serde_json::from_str(&std::fs::read_to_string(job_file_path).unwrap()).unwrap();
        assert_eq!(job_val.get("transport").and_then(Value::as_str), Some("paseo"));
        assert_eq!(job_val.get("paseo_agent_id").and_then(Value::as_str), Some("paseo-agent-job-test"));
    }

    #[test]
    fn an_agent_with_no_paseo_block_takes_old_path() {
        let cfg = serde_json::json!({
            "herding": {
                "agents": {
                    "regular-agent": ["bash", "-c", "echo ok"]
                }
            }
        });
        assert!(PaseoSpec::from_config(&cfg, "regular-agent").is_none());
    }

    #[test]
    fn run_refuses_when_paseo_config_is_invalid_before_job_file() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        std::fs::create_dir_all(&bee_dir).unwrap();
        let cfg = serde_json::json!({
            "herding": {
                "agents": {
                    "broken-paseo": {
                        "paseo": {
                            "model": "deepseek-flash"
                        }
                    }
                }
            }
        });
        std::fs::write(bee_dir.join("config.json"), serde_json::to_string(&cfg).unwrap()).unwrap();

        let root_str = main_root.display().to_string();
        let exit = run(&[
            "--agent",
            "broken-paseo",
            "--job-id",
            "job-broken",
            "--task",
            "broken task",
            "--main-root",
            &root_str,
            "--json",
        ]);
        assert_eq!(exit, ExitCode::FAILURE);
        assert!(!mailbox::job_path(&bee_dir, "job-broken").exists());
    }

    #[test]
    fn execute_continue_paseo_on_idle_agent_sends_prompt_and_returns_round_2_result() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.is_continue = true;
        opts.job_id = "job-c1".to_string();
        opts.task = "round 2 task".to_string();

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-c1",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
            "paseo_agent_id": "agent-idle-1",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, &opts.job_id),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, &opts.job_id, 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let r2_path = mailbox::result_path(&bee_dir, &opts.job_id, 2);
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("".to_string()),
            Ok("{\"Status\":\"idle\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_on_send(move || {
            std::fs::write(
                &r2_path,
                r#"{"status":"done","summary":"round 2 done","files_changed":["src/lib.rs"],"proof":"cargo test"}"#,
            )
            .unwrap();
        });

        let res = execute_continue_paseo(&opts, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(ref r) if r.round == 2 && r.status == MailboxStatus::Done));
        assert!(res.closed_pane);
        assert_eq!(res.pane_id, Some("agent-idle-1".to_string()));

        let calls = fake.calls.lock().unwrap();
        let send_call = calls
            .iter()
            .find(|c| c.first().map(|s| s.as_str()) == Some("send"))
            .expect("send call present");
        assert_eq!(send_call[1], "agent-idle-1");
        assert_eq!(send_call[2], "--behavior");
        assert_eq!(send_call[3], "interrupt");
        assert_eq!(send_call[4], "--no-wait");
        assert_eq!(send_call[5], "--");
        assert!(send_call[6].contains("brief-2.txt"));

        let archive_call = calls
            .iter()
            .find(|c| c.first().map(|s| s.as_str()) == Some("archive"))
            .expect("archive call present");
        assert_eq!(archive_call, &["archive", "--force", "agent-idle-1"]);

        let job_data: Value = serde_json::from_str(
            &std::fs::read_to_string(mailbox::job_path(&bee_dir, &opts.job_id)).unwrap(),
        )
        .unwrap();
        assert_eq!(job_data.get("round").and_then(Value::as_u64), Some(2));
    }

    #[test]
    fn execute_continue_paseo_ceiling_timeout_stops_agent_without_archiving() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.is_continue = true;
        opts.job_id = "job-c-ceiling".to_string();
        opts.ceiling_secs = 0;

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-c-ceiling",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
            "paseo_agent_id": "agent-ceiling-1",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, &opts.job_id),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, &opts.job_id, 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("".to_string()),
            Ok("{\"Status\":\"idle\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_continue_paseo(&opts, &fake);
        assert!(matches!(res.outcome, RunOutcome::TimedOutCeiling), "{:?}", res.outcome);
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert!(
            calls.iter().any(|c| c == &["stop", "agent-ceiling-1"]),
            "expected a stop call, got {calls:?}"
        );
        assert!(
            !calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("archive")),
            "ceiling timeout must not archive the agent, got {calls:?}"
        );
    }

    #[test]
    fn execute_continue_paseo_on_working_agent_refuses_with_no_send() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.is_continue = true;
        opts.job_id = "job-busy".to_string();

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-busy",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
            "paseo_agent_id": "agent-busy-1",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, &opts.job_id),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, &opts.job_id, 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_continue_paseo(&opts, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("paseo agent agent-busy-1 is not idle — FIX: wait for it to finish, then run bee herding run --continue job-busy"));
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert!(calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("inspect")));
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("send")));
    }

    #[test]
    fn execute_continue_paseo_with_no_paseo_agent_id_refuses() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.is_continue = true;
        opts.job_id = "job-no-agent".to_string();

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-no-agent",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, &opts.job_id),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, &opts.job_id, 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("".to_string()),
            Ok("{\"Status\":\"idle\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_continue_paseo(&opts, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("FIX:"));
                assert!(msg.contains("missing paseo_agent_id"));
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("inspect")));
        assert!(!calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("send")));
    }

    #[test]
    fn execute_continue_paseo_old_version_refuses_before_inspect() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.is_continue = true;
        opts.job_id = "job-old".to_string();

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-old",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
            "paseo_agent_id": "agent-old-1",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, &opts.job_id),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, &opts.job_id, 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.6.1\n".to_string()),
            Ok("".to_string()),
            Ok("{\"Status\":\"idle\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_continue_paseo(&opts, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("FIX:"));
                assert!(msg.contains("0.12.0"));
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], vec!["--version"]);
    }

    #[test]
    fn run_continue_on_paseo_job_routes_to_execute_continue_paseo() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, "job-route-test");
        std::fs::create_dir_all(&dir).unwrap();
        let job = serde_json::json!({
            "job_id": "job-route-test",
            "task": "round 1 task",
            "cwd": main_root.join("work").display().to_string(),
            "round": 1,
            "idle_timeout_secs": 3_600,
            "ceiling_secs": 3_600,
            "close_always": false,
            "created_at": "2026-01-01T00:00:00Z",
            "transport": "paseo",
        });
        std::fs::write(
            mailbox::job_path(&bee_dir, "job-route-test"),
            serde_json::to_string(&job).unwrap(),
        )
        .unwrap();
        std::fs::write(
            mailbox::result_path(&bee_dir, "job-route-test", 1),
            r#"{"status":"question","summary":"q1","files_changed":[],"proof":"n/a","question":{"text":"which way?","kind":"technical"}}"#,
        )
        .unwrap();

        let root_str = main_root.display().to_string();
        let exit = run(&[
            "--continue",
            "job-route-test",
            "--task",
            "round 2 task",
            "--main-root",
            &root_str,
            "--json",
        ]);
        assert_eq!(exit, ExitCode::FAILURE);
    }

    #[test]
    fn execute_paseo_blocked_then_result_returns_result() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let dir_clone = dir.clone();
        let count = std::sync::atomic::AtomicUsize::new(0);
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-blocked-result\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_on_inspect(move || {
            let c = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if c >= 1 {
                let res_path = dir_clone.join("result-1.json");
                if !res_path.exists() {
                    let _ = std::fs::create_dir_all(&dir_clone);
                    let res = serde_json::json!({
                        "status": "done",
                        "summary": "finished work",
                        "files_changed": [],
                        "proof": "cargo test",
                    });
                    let _ = std::fs::write(&res_path, serde_json::to_string(&res).unwrap());
                }
            }
        });

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::Result(ref r) => {
                assert_eq!(r.status, MailboxStatus::Done);
                assert_eq!(r.summary, "finished work");
            }
            ref other => panic!("expected Result, got {other:?}"),
        }
        assert_eq!(res.pane_id, Some("paseo-agent-blocked-result".to_string()));
    }

    #[test]
    fn execute_paseo_blocked_until_idle_timeout_times_out_with_log_tail_in_message() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.idle_timeout_secs = 1;

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-timeout\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_logs(Ok("last log line 1\nlast log line 2\n".to_string()));

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::TimedOutIdle(ref msg) => {
                assert!(msg.contains("no heartbeat for 1s (idle timeout) — agent kept for inspection: paseo logs paseo-agent-timeout"), "{msg}");
                assert!(msg.contains("last log line 1"), "{msg}");
                assert!(msg.contains("last log line 2"), "{msg}");
            }
            ref other => panic!("expected TimedOutIdle, got {other:?}"),
        }
    }

    #[test]
    fn execute_paseo_ceiling_timeout_stops_agent_without_archiving() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.ceiling_secs = 0;

        let spec = pi_spec();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-ceiling\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::TimedOutCeiling), "{:?}", res.outcome);
        assert!(!res.closed_pane);

        let calls = fake.calls.lock().unwrap();
        assert!(
            calls.iter().any(|c| c == &["stop", "paseo-agent-ceiling"]),
            "expected a stop call, got {calls:?}"
        );
        assert!(
            !calls.iter().any(|c| c.first().map(|s| s.as_str()) == Some("archive")),
            "ceiling timeout must not archive the agent, got {calls:?}"
        );
    }

    #[test]
    fn execute_paseo_run_writes_one_ledger_row() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-ledger\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let ledger_path = wave_ledger::wave_ledger_path(main_root);
        assert!(ledger_path.exists(), "wave-ledger.jsonl should exist");
        let content = std::fs::read_to_string(&ledger_path).unwrap();
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 1, "expected exactly one ledger row: {content}");
        let row: Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(row["wave_id"], opts.job_id);
        assert_eq!(row["workers"][0]["pane_id"], "paseo-agent-ledger");
    }

    #[test]
    fn wait_for_round_paseo_idle_after_working_nudges_once_and_ends_on_second_idle() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-si-1";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-si\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Idle),
            Some(paseo::WaitStatus::Idle),
        ]);

        let mut clock = 0i64;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-si",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::TimedOutIdle);
        assert!(silent_idle_cell.get());

        let calls = fake.calls.lock().unwrap();
        let send_calls: Vec<_> = calls.iter().filter(|c| c.first().map(|s| s.as_str()) == Some("send")).collect();
        assert_eq!(send_calls.len(), 1);
        assert_eq!(send_calls[0][2], "--behavior");
        assert_eq!(send_calls[0][3], "interrupt");
        assert_eq!(send_calls[0][4], "--no-wait");
        assert_eq!(send_calls[0][5], "--");
        assert!(send_calls[0][6].contains("brief-1.txt"));
        assert!(send_calls[0][6].contains("result-1.json"));
    }

    #[test]
    fn wait_for_round_paseo_inspect_fallback_idle_nudge_sends_with_interrupt_behavior() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-inspect-nudge";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-in\"}\n".to_string()),
            Ok("{\"Status\":\"idle\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Timeout),
            Some(paseo::WaitStatus::Error),
        ]);

        let mut clock = 0i64;
        let silent_idle_cell = std::cell::Cell::new(false);

        let _ = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-in",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                let current = clock;
                clock += 200;
                current
            },
        );

        let calls = fake.calls.lock().unwrap();
        let send_calls: Vec<_> = calls.iter().filter(|c| c.first().map(|s| s.as_str()) == Some("send")).collect();
        assert_eq!(send_calls.len(), 1);
        assert_eq!(send_calls[0][1], "agent-in");
        assert_eq!(send_calls[0][2], "--behavior");
        assert_eq!(send_calls[0][3], "interrupt");
        assert_eq!(send_calls[0][4], "--no-wait");
        assert_eq!(send_calls[0][5], "--");
        assert!(send_calls[0][6].contains("brief-1.txt"));
        assert!(send_calls[0][6].contains("result-1.json"));
    }

    #[test]
    fn wait_for_round_paseo_timeout_keeps_the_run_alive() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-timeout-alive";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-ta\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Timeout),
        ]);

        let mut clock = 0i64;
        let mut ticks = 0u32;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-ta",
            1,
            0,
            2,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                ticks += 1;
                if ticks == 8 {
                    std::fs::write(
                        dir.join("result-1.json"),
                        r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
                    )
                    .unwrap();
                }
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert!(!silent_idle_cell.get());
    }

    #[test]
    fn wait_for_round_paseo_hung_wait_falls_back_to_inspect_and_keeps_a_running_agent_alive() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-hung-wait";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-hw\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let mut wait_src = FakeWaitSource::new(vec![]);

        let mut clock = 0i64;
        let mut ticks = 0u32;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-hw",
            1,
            0,
            120,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                ticks += 1;
                if ticks == 400 {
                    std::fs::write(
                        dir.join("result-1.json"),
                        r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
                    )
                    .unwrap();
                }
                let current = clock;
                clock += 1000;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert!(wait_src.cancel_count > 1, "cancels: {}", wait_src.cancel_count);
        assert!(wait_src.armed_timeouts.len() > 1, "arms: {:?}", wait_src.armed_timeouts);
    }

    #[test]
    fn wait_for_round_paseo_permission_then_idle() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-perm-idle";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-pi\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_inspect_queue(vec![
            Ok("{\"Status\":\"idle\"}\n".to_string()),
        ]);

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Permission),
        ]);

        let mut clock = 0i64;
        let mut ticks = 0u32;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-pi",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                ticks += 1;
                if ticks == 20 {
                    std::fs::write(
                        dir.join("result-1.json"),
                        r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
                    )
                    .unwrap();
                }
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
    }

    #[test]
    fn wait_for_round_paseo_error_switches_to_inspect_fallback_and_three_dead_inspects_die() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-err-died";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-ed\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_inspect_queue(vec![
            Ok("{\"Status\":\"closed\"}\n".to_string()),
            Ok("{\"Status\":\"closed\"}\n".to_string()),
            Ok("{\"Status\":\"closed\"}\n".to_string()),
        ]);

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Error),
        ]);

        let mut clock = 0i64;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-ed",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                let current = clock;
                clock += 200;
                current
            },
        );

        assert!(matches!(decision, PollDecision::Died { .. }));
    }

    #[test]
    fn wait_for_round_paseo_no_wait_is_armed_while_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-no-arm-blocked";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-nab\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_inspect_queue(vec![
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
        ]);

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Permission),
        ]);

        let mut clock = 0i64;
        let mut ticks = 0u32;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-nab",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                ticks += 1;
                if ticks == 35 {
                    std::fs::write(
                        dir.join("result-1.json"),
                        r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
                    )
                    .unwrap();
                }
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert_eq!(wait_src.armed_timeouts.len(), 1);
    }

    #[test]
    fn wait_for_round_paseo_cancel_kills_child_on_every_round_exit() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-cancel-exit";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-ce\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let mut wait_src = FakeWaitSource::new(vec![]);
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-ce",
            1,
            0,
            60,
            3600,
            &fake,
            None,
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || 0,
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert!(wait_src.cancel_count > 0);
        assert!(!wait_src.active);
    }

    #[test]
    fn wait_for_round_paseo_post_spawn_inspect_records_model() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let bee_dir = main_root.join(".bee");
        let job_id = "job-post-spawn-model";
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let job_file = mailbox::job_path(&bee_dir, job_id);
        let job_val = serde_json::json!({
            "job_id": job_id,
            "round": 1,
        });
        std::fs::write(&job_file, serde_json::to_string(&job_val).unwrap()).unwrap();

        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-psm\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"Model\":\"claude-3-5-sonnet\",\"Thinking\":\"high\",\"Mode\":\"default\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("claude-3-5-sonnet".to_string()),
            thinking: Some("high".to_string()),
            mode: None,
            isolated_config: false,
        };

        let mut wait_src = FakeWaitSource::new(vec![]);
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            job_id,
            "agent-psm",
            1,
            0,
            60,
            3600,
            &fake,
            Some(&spec),
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || 0,
        );

        assert_eq!(decision, PollDecision::ResultReady);

        let content = std::fs::read_to_string(&job_file).unwrap();
        let parsed: Value = serde_json::from_str(&content).unwrap();
        assert_eq!(parsed["paseo_model_observed"], "claude-3-5-sonnet");
        assert_eq!(parsed["paseo_thinking_observed"], "high");
        assert_eq!(parsed["paseo_mode_observed"], "default");

        let later = paseo::PaseoInspect { model: Some("other".into()), mode: Some("plan".into()), ..Default::default() };
        record_observed_model(&bee_dir, job_id, "agent-psm", &later, Some(&spec));
        let again: Value = serde_json::from_str(&std::fs::read_to_string(&job_file).unwrap()).unwrap();
        assert_eq!(again["paseo_mode_observed"], "default");
        assert_eq!(again["paseo_model_observed"], "claude-3-5-sonnet");
    }

    fn flash_spec() -> PaseoSpec {
        PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: Some("medium".to_string()),
            mode: None,
            isolated_config: false,
        }
    }

    fn mismatch_job(main_root: &Path, job_id: &str, refuse: bool, result_ready: bool) -> PathBuf {
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(mailbox::job_path(&bee_dir, job_id), r#"{"round":1}"#).unwrap();
        if refuse {
            std::fs::write(
                bee_dir.join("config.json"),
                r#"{"herding":{"paseo":{"on_model_mismatch":"refuse"}}}"#,
            )
            .unwrap();
        }
        if result_ready {
            std::fs::write(
                dir.join("result-1.json"),
                r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
            )
            .unwrap();
        }
        bee_dir
    }

    fn drive_mismatch(bee_dir: &Path, job_id: &str, inspect: &str) -> (PollDecision, Vec<Vec<String>>) {
        let fake = inspect_fake(inspect);
        let mut wait_src = FakeWaitSource::new(vec![]);
        let silent = std::cell::Cell::new(false);
        let mut clock = 0i64;
        let decision = wait_for_round_paseo_driven(
            bee_dir,
            job_id,
            "agent-mm",
            1,
            0,
            5,
            3600,
            &fake,
            Some(&flash_spec()),
            &silent,
            &mut wait_src,
            Duration::from_millis(0),
            |_| {},
            || {
                clock += 1_000;
                clock
            },
        );
        let calls = fake.calls.lock().unwrap().clone();
        (decision, calls)
    }

    const FLASH_OFF: &str = r#"{"Status":"running","Model":"deepseek-flash","Thinking":"off"}"#;

    fn stopped(calls: &[Vec<String>]) -> bool {
        calls.iter().any(|c| c == &["stop", "agent-mm"])
    }

    #[test]
    fn a_mismatch_without_the_refuse_config_only_warns_and_keeps_polling() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = mismatch_job(tmp.path(), "job-mm-warn", false, false);
        let (decision, calls) = drive_mismatch(&bee_dir, "job-mm-warn", FLASH_OFF);
        assert_eq!(decision, PollDecision::TimedOutIdle);
        assert!(!stopped(&calls), "{calls:?}");
        let job = read_job(&mailbox::job_path(&bee_dir, "job-mm-warn"));
        assert_eq!(job["paseo_model_mismatch"], Value::Bool(true));
    }

    #[test]
    fn refuse_stops_the_agent_when_the_mismatch_is_seen_while_polling() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = mismatch_job(tmp.path(), "job-mm-refuse", true, false);
        let (decision, calls) = drive_mismatch(&bee_dir, "job-mm-refuse", FLASH_OFF);
        assert_eq!(decision, PollDecision::ModelMismatch);
        assert!(stopped(&calls), "{calls:?}");
        assert!(!calls.iter().any(|c| c.first().map(String::as_str) == Some("archive")), "{calls:?}");
    }

    #[test]
    fn refuse_never_fires_once_the_worker_has_finished() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = mismatch_job(tmp.path(), "job-mm-done", true, true);
        let (decision, calls) = drive_mismatch(&bee_dir, "job-mm-done", FLASH_OFF);
        assert_eq!(decision, PollDecision::ResultReady);
        assert!(!stopped(&calls), "{calls:?}");
    }

    #[test]
    fn refuse_never_fires_on_the_sentinel_model_and_thinking() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = mismatch_job(tmp.path(), "job-mm-sentinel", true, false);
        let (decision, calls) =
            drive_mismatch(&bee_dir, "job-mm-sentinel", r#"{"Status":"running","Model":"-","Thinking":"auto"}"#);
        assert_eq!(decision, PollDecision::TimedOutIdle);
        assert!(!stopped(&calls), "{calls:?}");
    }

    fn paseo_mismatch_run(refuse: bool, result_ready: bool) -> (tempfile::TempDir, Options, ExecResult, Vec<Vec<String>>) {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), false);
        opts.close_always = true;
        mismatch_job(tmp.path(), &opts.job_id, refuse, result_ready);
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-mm\"}\n".to_string()),
            Ok(FLASH_OFF.to_string()),
            Ok("archived\n".to_string()),
        );
        let res = execute_paseo(&opts, &flash_spec(), &fake);
        let calls = fake.calls.lock().unwrap().clone();
        (tmp, opts, res, calls)
    }

    #[test]
    fn a_refused_run_ends_with_reason_model_mismatch_naming_both_sides_and_two_fixes() {
        let (_tmp, opts, res, calls) = paseo_mismatch_run(true, false);
        let RunOutcome::ModelMismatch(msg) = &res.outcome else {
            panic!("expected a model_mismatch refusal, got {:?}", res.outcome);
        };
        for needle in ["deepseek-flash", "thinking off", "thinking medium", "paseo block", "on_model_mismatch to warn"] {
            assert!(msg.contains(needle), "missing {needle}: {msg}");
        }
        assert!(stopped(&calls), "{calls:?}");
        assert!(!calls.iter().any(|c| c.first().map(String::as_str) == Some("archive")), "no archive on refuse: {calls:?}");
        assert!(!res.closed_pane);
        assert_eq!(exit_code_for(&res.outcome), ExitCode::FAILURE);

        let env = result_envelope(&opts, &res, "paseo", None);
        assert_eq!(env["outcome"], "model_mismatch");
        assert_eq!(env["error"].as_str(), Some(msg.as_str()));
        assert_eq!(env["model_mismatch"]["observed"]["thinking"], "off");
    }

    #[test]
    fn a_warned_run_keeps_its_result_and_the_envelope_carries_model_mismatch() {
        let (_tmp, opts, res, calls) = paseo_mismatch_run(false, true);
        assert_eq!(outcome_label(&res.outcome), "done");
        assert!(!stopped(&calls), "{calls:?}");
        let env = result_envelope(&opts, &res, "paseo", None);
        assert_eq!(
            env["model_mismatch"],
            serde_json::json!({
                "configured": {"model": "deepseek-flash", "thinking": "medium"},
                "observed": {"model": "deepseek-flash", "thinking": "off"}
            })
        );
    }

    #[test]
    fn handback_fields_round_trip_into_the_run_envelope() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        let dir = mailbox::mailbox_dir(&tmp.path().join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"half","files_changed":[],"proof":"p","reaction":"partial","skipped":["e2e — no browser"],"unknowns":["the API is stable"],"found":["a dead flag"]}"#,
        )
        .unwrap();
        let result = execute(&opts, &FakeHerdr::new());
        let env = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(env["reaction"], "partial");
        assert_eq!(env["skipped"], serde_json::json!(["e2e — no browser"]));
        assert_eq!(env["unknowns"], serde_json::json!(["the API is stable"]));
        assert_eq!(env["found"], serde_json::json!(["a dead flag"]));
        assert_eq!(env["stopped_missing"], Value::Bool(true));
        assert!(env.get("stopped").is_none());
        assert!(env.get("model_mismatch").is_none());

        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"half","files_changed":[],"proof":"p","reaction":"partial","stopped":"the parser — it never ran","skipped":"wrong"}"#,
        )
        .unwrap();
        let result = execute(&opts, &FakeHerdr::new());
        let env = result_envelope(&opts, &result, "herdr", None);
        assert_eq!(env["stopped"], "the parser — it never ran");
        for key in ["stopped_missing", "skipped", "unknowns", "found"] {
            assert!(env.get(key).is_none(), "unexpected {key}: {env}");
        }
    }

    fn dissent_run_with(main_root: &Path, dissent: &str) -> (Options, ExecResult) {
        let mut opts = test_options(main_root, false);
        opts.cell_id = Some("demo-1".to_string());
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            format!(r#"{{"status":"blocked","summary":"again","files_changed":[],"proof":"n/a","dissent":{dissent}}}"#),
        )
        .unwrap();
        let result = execute(&opts, &FakeHerdr::new());
        (opts, result)
    }

    #[test]
    fn a_dissent_after_a_verdict_is_recorded_only_with_new_evidence() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        seed_cell(main_root, "demo-1");
        crate::verbs::cells::record_dissent(main_root, "demo-1", "first", "alt", "consider", None, false).unwrap();
        crate::verbs::cells::record_dissent_verdict(main_root, "demo-1", "reject", "the cell stands").unwrap();

        let (opts, result) =
            dissent_run_with(main_root, r#"{"claim":"still wrong","alternative":"alt","severity":"consider"}"#);
        let refused = transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), carried_dissent(&result));
        assert!(!refused.recorded);
        assert!(refused.error.as_deref().unwrap().contains("reject"), "{refused:?}");
        let env = result_envelope(&opts, &result, "herdr", Some(&refused));
        assert_eq!(env["dissent_recorded"], Value::Bool(false));
        assert!(env["dissent_error"].is_string());

        let (opts, result) = dissent_run_with(
            main_root,
            r#"{"claim":"still wrong","alternative":"alt","severity":"consider","new_evidence":"the log shows the cursor reset"}"#,
        );
        let transcript = transcribe_dissent(&opts.main_root, opts.cell_id.as_deref(), carried_dissent(&result));
        assert_eq!(transcript, DissentTranscript { recorded: true, error: None });
        let cell: Value = serde_json::from_str(
            &std::fs::read_to_string(main_root.join(".bee/cells/demo-1.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(cell.pointer("/trace/dissent/1/new_evidence"), Some(&serde_json::json!("the log shows the cursor reset")));
        let env = result_envelope(&opts, &result, "herdr", Some(&transcript));
        assert_eq!(env["dissent"]["new_evidence"], "the log shows the cursor reset");
    }

    fn usage_job(bee_dir: &Path, job_id: &str) -> PathBuf {
        std::fs::create_dir_all(mailbox::mailbox_dir(bee_dir, job_id)).unwrap();
        let job_file = mailbox::job_path(bee_dir, job_id);
        std::fs::write(&job_file, r#"{"job_id":"j","round":1}"#).unwrap();
        job_file
    }

    fn inspect_fake(inspect: &str) -> FakePaseoCli {
        FakePaseoCli::new(Ok("0.11.2\n".into()), Ok(String::new()), Ok(inspect.to_string()), Ok("archived\n".into()))
    }

    fn read_job(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn round_usage_takes_inspect_last_usage_when_present() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_file = usage_job(&bee_dir, "job-u-inspect");
        let fake = inspect_fake(r#"{"Status":"idle","LastUsage":{"inputTokens":120,"outputTokens":45,"cachedInputTokens":10,"totalCostUsd":0.02}}"#);
        record_round_usage(&bee_dir, "job-u-inspect", "agent-u", &fake, Some("claude"), None, tmp.path());
        let job = read_job(&job_file);
        assert_eq!(
            job["usage"],
            serde_json::json!({"input":120,"output":45,"cache_read":10,"cache_write":null,"total_tokens":165,"cost_usd":0.02,"cost_basis":"provider","source":"inspect"})
        );
        assert!(job.get("usage_unavailable").is_none());
    }

    #[test]
    fn round_usage_sums_the_pi_session_file_when_last_usage_is_null() {
        assert_pi_session_usage(r#"{"Status":"idle","LastUsage":null}"#);
    }

    #[test]
    fn round_usage_sums_the_pi_session_file_when_last_usage_has_no_known_numbers() {
        assert_pi_session_usage(r#"{"Status":"idle","LastUsage":{}}"#);
    }

    fn assert_pi_session_usage(inspect: &str) {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_file = usage_job(&bee_dir, "job-u-pi");
        let session = tmp.path().join("session.jsonl");
        std::fs::write(
            &session,
            [
                r#"{"type":"session","id":"s1"}"#,
                r#"{"type":"message","message":{"role":"assistant","usage":{"input":100,"output":20,"cacheRead":5,"cacheWrite":1,"totalTokens":126,"cost":{"total":0.5}}}}"#,
                "not json",
                r#"{"type":"message","message":{"role":"user"}}"#,
                r#"{"type":"message","usage":{"input":10,"output":2,"cacheRead":0,"cacheWrite":0,"totalTokens":12,"cost":{"total":0.25}}}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let home = tmp.path().join("paseo");
        std::fs::create_dir_all(home.join("agents/proj")).unwrap();
        std::fs::write(
            home.join("agents/proj/agent-pi.json"),
            serde_json::json!({"id":"agent-pi","provider":"pi","persistence":{"nativeHandle":session.display().to_string()}}).to_string(),
        )
        .unwrap();
        let fake = inspect_fake(inspect);
        record_round_usage(&bee_dir, "job-u-pi", "agent-pi", &fake, None, Some(&home), tmp.path());
        let job = read_job(&job_file);
        assert_eq!(
            job["usage"],
            serde_json::json!({"input":110,"output":22,"cache_read":5,"cache_write":1,"total_tokens":138,"cost_usd":0.75,"cost_basis":"provider","source":"pi-session"})
        );
        assert!(job.get("usage_unavailable").is_none());
    }

    #[test]
    fn round_usage_is_null_with_a_reason_when_no_source_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let fake = inspect_fake(r#"{"Status":"idle","LastUsage":null}"#);

        let pi_job = usage_job(&bee_dir, "job-u-none");
        record_round_usage(&bee_dir, "job-u-none", "agent-none", &fake, Some("pi"), None, tmp.path());
        let job = read_job(&pi_job);
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].as_str().unwrap().contains("nativeHandle"), "{job}");

        let codex_job = usage_job(&bee_dir, "job-u-codex");
        record_round_usage(&bee_dir, "job-u-codex", "agent-codex", &fake, Some("codex"), None, tmp.path());
        let job = read_job(&codex_job);
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].as_str().unwrap().contains("provider codex"), "{job}");

        let empty = tmp.path().join("empty.jsonl");
        std::fs::write(&empty, "{\"type\":\"session\"}\n").unwrap();
        let home = tmp.path().join("paseo");
        std::fs::create_dir_all(home.join("agents/p")).unwrap();
        std::fs::write(
            home.join("agents/p/agent-empty.json"),
            serde_json::json!({"id":"agent-empty","provider":"pi","persistence":{"nativeHandle":empty.display().to_string()}}).to_string(),
        )
        .unwrap();
        let empty_job = usage_job(&bee_dir, "job-u-empty");
        record_round_usage(&bee_dir, "job-u-empty", "agent-empty", &fake, None, Some(&home), tmp.path());
        let job = read_job(&empty_job);
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].as_str().unwrap().contains("no usage entries"), "{job}");
    }

    fn claude_transcript(path: &Path) {
        let ev = |req: &str, i: u32, o: u32, cw: u32, cr: u32| {
            serde_json::json!({"type":"assistant","requestId":req,"message":{"model":"claude-x","usage":{"input_tokens":i,"output_tokens":o,"cache_creation_input_tokens":cw,"cache_read_input_tokens":cr}}}).to_string()
        };
        std::fs::write(path, [ev("r1", 10, 4, 3, 100), ev("r1", 10, 4, 3, 100), ev("r2", 20, 6, 0, 50)].join("\n")).unwrap();
    }

    fn assert_claude_usage(usage: &Value) {
        assert_eq!(
            *usage,
            serde_json::json!({"input":30,"output":10,"cache_read":150,"cache_write":3,"total_tokens":193,"cost_usd":null,"cost_basis":"subscription","source":"claude-transcript"})
        );
    }

    fn claude_projects(tmp: &Path, sid: &str) -> PathBuf {
        let root = tmp.join("projects");
        std::fs::create_dir_all(root.join("-work")).unwrap();
        claude_transcript(&root.join("-work").join(format!("{sid}.jsonl")));
        root
    }

    #[test]
    fn a_paseo_claude_round_without_last_usage_sums_the_claude_transcript() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_file = usage_job(&bee_dir, "job-u-claude");
        let root = claude_projects(tmp.path(), "sess-abc");
        let home = tmp.path().join("paseo");
        std::fs::create_dir_all(home.join("agents/proj")).unwrap();
        std::fs::write(
            home.join("agents/proj/agent-c.json"),
            serde_json::json!({"id":"agent-c","provider":"claude","persistence":{"nativeHandle":"sess-abc"}}).to_string(),
        )
        .unwrap();
        let fake = inspect_fake(r#"{"Status":"idle","LastUsage":null}"#);
        record_round_usage(&bee_dir, "job-u-claude", "agent-c", &fake, Some("claude"), Some(&home), &root);
        let job = read_job(&job_file);
        assert_claude_usage(&job["usage"]);
        assert!(job.get("usage_unavailable").is_none());
    }

    #[test]
    fn a_paseo_claude_round_names_the_missing_transcript() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_file = usage_job(&bee_dir, "job-u-claude-miss");
        let home = tmp.path().join("paseo");
        std::fs::create_dir_all(home.join("agents/proj")).unwrap();
        std::fs::write(
            home.join("agents/proj/agent-m.json"),
            serde_json::json!({"id":"agent-m","provider":"claude","persistence":{"nativeHandle":"ghost-sess"}}).to_string(),
        )
        .unwrap();
        let fake = inspect_fake(r#"{"Status":"idle","LastUsage":null}"#);
        record_round_usage(&bee_dir, "job-u-claude-miss", "agent-m", &fake, Some("claude"), Some(&home), &tmp.path().join("projects"));
        let job = read_job(&job_file);
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].as_str().unwrap().contains("ghost-sess.jsonl"), "{job}");
    }

    #[test]
    fn cost_basis_is_provider_for_a_billed_row_and_zero_priced_for_a_zero_row() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let billed = usage_job(&bee_dir, "job-u-billed");
        let zero = usage_job(&bee_dir, "job-u-zero");
        let billed_fake = inspect_fake(r#"{"Status":"idle","LastUsage":{"inputTokens":5,"outputTokens":5,"totalCostUsd":0.5}}"#);
        let zero_fake = inspect_fake(r#"{"Status":"idle","LastUsage":{"inputTokens":5,"outputTokens":5,"totalCostUsd":0}}"#);
        record_round_usage(&bee_dir, "job-u-billed", "a", &billed_fake, Some("pi"), None, tmp.path());
        record_round_usage(&bee_dir, "job-u-zero", "a", &zero_fake, Some("pi"), None, tmp.path());
        assert_eq!(read_job(&billed)["usage"]["cost_basis"], "provider");
        assert_eq!(read_job(&zero)["usage"]["cost_basis"], "zero-priced");
    }

    #[test]
    fn claude_session_usage_sums_the_transcript_or_names_the_missing_one() {
        let tmp = tempfile::tempdir().unwrap();
        let root = claude_projects(tmp.path(), "sess1");
        assert_claude_usage(&Value::Object(claude_session_usage("sess1", &root).unwrap()));
        let err = claude_session_usage("nope", &root).unwrap_err();
        assert!(err.contains("nope.jsonl"), "{err}");
    }

    #[test]
    fn a_claude_session_job_never_ends_a_round_without_a_usage_key() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = test_options(tmp.path(), false);
        seed_done_result(tmp.path(), &opts.job_id);
        let fake = FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy"));
        run_claude_session(&opts, &fake);
        let job = read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id));
        assert!(job.get("usage").is_some(), "{job}");
        assert!(job["usage"].is_object() || job["usage_unavailable"].as_str().is_some_and(|r| r.contains("sess1")), "{job}");
    }

    #[test]
    fn the_pane_path_reads_the_claude_transcript_or_names_the_agent_without_a_source() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_file = usage_job(&bee_dir, "job-u-pane");
        let transcript = tmp.path().join("t.jsonl");
        claude_transcript(&transcript);
        std::fs::write(
            mailbox::activity_path(&bee_dir, "job-u-pane"),
            serde_json::json!({"transcript_path": transcript.display().to_string()}).to_string(),
        )
        .unwrap();
        write_job_usage(&bee_dir, "job-u-pane", pane_usage(&bee_dir, "job-u-pane", "claude"));
        assert_claude_usage(&read_job(&job_file)["usage"]);

        write_job_usage(&bee_dir, "job-u-pane", pane_usage(&bee_dir, "job-u-pane", "codex"));
        let job = read_job(&job_file);
        assert_eq!(job["usage"], Value::Null);
        assert!(job["usage_unavailable"].as_str().unwrap().contains("pane agent codex"), "{job}");

        let bare = usage_job(&bee_dir, "job-u-pane-bare");
        write_job_usage(&bee_dir, "job-u-pane-bare", pane_usage(&bee_dir, "job-u-pane-bare", "claude"));
        assert!(read_job(&bare)["usage_unavailable"].as_str().unwrap().contains("activity.json"));
    }

    #[test]
    fn a_pane_run_ends_its_round_with_a_usage_key() {
        let tmp = tempfile::tempdir().unwrap();
        let opts = limits_options(tmp.path());
        seed_done_result(tmp.path(), &opts.job_id);
        execute(&opts, &FakeHerdr::new());
        let job = read_job(&mailbox::job_path(&tmp.path().join(".bee"), &opts.job_id));
        assert!(job.get("usage").is_some() && job["usage_unavailable"].is_string(), "{job}");
    }

    #[test]
    fn the_role_flag_lands_in_job_json_and_a_run_without_it_writes_null() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_str().unwrap();
        let with = parse_options(&["--task", "t", "--main-root", root, "--role", "worker"]).unwrap();
        assert_eq!(with.role.as_deref(), Some("worker"));
        let without = parse_options(&["--task", "t", "--main-root", root]).unwrap();
        assert_eq!(without.role, None);
        let read = |job_id: &str| read_job(&mailbox::job_path(&tmp.path().join(".bee"), job_id));
        let mut opts = test_options(tmp.path(), true);
        opts.job_id = "job-role-new".to_string();
        opts.role = Some("worker".to_string());
        execute_new(&opts, &PanicHerdr);
        assert_eq!(read("job-role-new")["role"], "worker");
        opts.job_id = "job-role-nopane".to_string();
        execute_no_pane(&opts);
        assert_eq!(read("job-role-nopane")["role"], "worker");
        let mut bare = test_options(tmp.path(), true);
        bare.job_id = "job-role-none".to_string();
        execute_new(&bare, &PanicHerdr);
        assert_eq!(read("job-role-none")["role"], Value::Null);
    }

    #[test]
    fn the_role_lands_in_the_paseo_and_claude_session_job_json() {
        let tmp = tempfile::tempdir().unwrap();
        let mut opts = test_options(tmp.path(), true);
        opts.role = Some("scout".to_string());
        opts.job_id = "job-role-cs".to_string();
        execute_claude_session_paced(&opts, &claude_session_spec(), &FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy")), Duration::from_millis(1), 1);
        assert_eq!(read_job(&mailbox::job_path(&tmp.path().join(".bee"), "job-role-cs"))["role"], "scout");
        opts.job_id = "job-role-paseo".to_string();
        let spec = PaseoSpec { provider: "pi".to_string(), model: None, thinking: None, mode: None, isolated_config: false };
        execute_paseo(&opts, &spec, &inspect_fake("{}"));
        assert_eq!(read_job(&mailbox::job_path(&tmp.path().join(".bee"), "job-role-paseo"))["role"], "scout");
    }

    #[test]
    fn execute_paseo_failed_send_still_lets_second_silent_idle_end_round() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.job_id = "job-failed-send".to_string();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-fs\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let mut fake = fake;
        fake.send = Err("failed to send".to_string());

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Idle),
            Some(paseo::WaitStatus::Idle),
        ]);

        let mut clock = 0i64;
        let silent_idle_cell = std::cell::Cell::new(false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            &opts.job_id,
            "agent-fs",
            1,
            0,
            60,
            3600,
            &fake,
            Some(&spec),
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::TimedOutIdle);
        assert!(silent_idle_cell.get());
    }

    #[test]
    fn execute_paseo_result_after_nudge_returns_result() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.job_id = "job-result-after-nudge".to_string();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let dir_clone = dir.clone();
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-ran\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_on_send(move || {
            std::fs::write(
                dir_clone.join("result-1.json"),
                r#"{"status":"done","summary":"completed after nudge","files_changed":[],"proof":"ok"}"#,
            )
            .unwrap();
        });

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Idle),
        ]);

        let mut clock = 0i64;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            &opts.job_id,
            "agent-ran",
            1,
            0,
            60,
            3600,
            &fake,
            Some(&spec),
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
        assert!(!silent_idle_cell.get());
    }

    #[test]
    fn execute_paseo_no_send_while_working_or_blocked() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.job_id = "job-no-send".to_string();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-ns\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_inspect_queue(vec![
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
            Ok("{\"Status\":\"running\",\"PendingPermissions\":[{\"id\":\"p1\",\"tool\":\"bash\"}]}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
        ]);

        let mut wait_src = FakeWaitSource::new(vec![
            Some(paseo::WaitStatus::Permission),
        ]);

        let mut clock = 0i64;
        let mut ticks = 0u32;
        let silent_idle_cell = std::cell::Cell::new(false);

        let decision = wait_for_round_paseo_driven(
            &bee_dir,
            &opts.job_id,
            "agent-ns",
            1,
            0,
            60,
            3600,
            &fake,
            Some(&spec),
            &silent_idle_cell,
            &mut wait_src,
            Duration::from_millis(200),
            |_| {},
            || {
                ticks += 1;
                if ticks == 33 {
                    std::fs::write(
                        dir.join("result-1.json"),
                        r#"{"status":"done","summary":"ok","files_changed":[],"proof":"ok"}"#,
                    )
                    .unwrap();
                }
                let current = clock;
                clock += 200;
                current
            },
        );

        assert_eq!(decision, PollDecision::ResultReady);
        let calls = fake.calls.lock().unwrap();
        let send_calls: Vec<_> = calls.iter().filter(|c| c.first().map(|s| s.as_str()) == Some("send")).collect();
        assert_eq!(send_calls.len(), 0);
    }

    #[test]
    fn execute_paseo_observed_model_and_thinking_land_in_job_json() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-chat".to_string()),
            thinking: Some("high".to_string()),
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-obs\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"Model\":\"deepseek/deepseek-chat\",\"Thinking\":\"HIGH\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, &opts.job_id)).unwrap()).unwrap();
        assert_eq!(job_data.get("paseo_model_observed").and_then(Value::as_str), Some("deepseek/deepseek-chat"));
        assert_eq!(job_data.get("paseo_thinking_observed").and_then(Value::as_str), Some("HIGH"));
        assert!(job_data.get("paseo_model_mismatch").is_none());
    }

    #[test]
    fn execute_paseo_sentinels_write_unverified_with_no_warning() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-chat".to_string()),
            thinking: Some("high".to_string()),
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-sentinels\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"Model\":\"-\",\"Thinking\":\"auto\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, &opts.job_id)).unwrap()).unwrap();
        assert_eq!(job_data.get("paseo_model_observed").and_then(Value::as_str), Some("unverified"));
        assert_eq!(job_data.get("paseo_thinking_observed").and_then(Value::as_str), Some("unverified"));
        assert!(job_data.get("paseo_model_mismatch").is_none());
    }

    #[test]
    fn execute_paseo_provider_prefixed_equal_model_is_no_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("claude-3-5-sonnet".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-prefix\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"Model\":\"anthropic/claude-3-5-sonnet\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, &opts.job_id)).unwrap()).unwrap();
        assert_eq!(job_data.get("paseo_model_observed").and_then(Value::as_str), Some("anthropic/claude-3-5-sonnet"));
        assert!(job_data.get("paseo_model_mismatch").is_none());
    }

    #[test]
    fn execute_paseo_real_mismatch_writes_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("claude-3-5-sonnet".to_string()),
            thinking: Some("high".to_string()),
            mode: None,
            isolated_config: false,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"paseo-agent-mismatch\"}\n".to_string()),
            Ok("{\"Status\":\"running\",\"Model\":\"gpt-4o\",\"Thinking\":\"low\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &spec, &fake);
        assert!(matches!(res.outcome, RunOutcome::Result(_)));

        let job_data: Value = serde_json::from_str(&std::fs::read_to_string(mailbox::job_path(&bee_dir, &opts.job_id)).unwrap()).unwrap();
        assert_eq!(job_data.get("paseo_model_observed").and_then(Value::as_str), Some("gpt-4o"));
        assert_eq!(job_data.get("paseo_thinking_observed").and_then(Value::as_str), Some("low"));
        assert_eq!(job_data.get("paseo_model_mismatch").and_then(Value::as_bool), Some(true));
    }

    #[test]
    fn execute_paseo_timed_out_spawn_names_labelled_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);

        let spec = PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        };

        let label = format!("bee_job={}", opts.job_id);
        let ls_json = serde_json::json!([
            {
                "id": "agent-orphan-99",
                "labels": [label]
            }
        ])
        .to_string();

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("paseo timed out after 15s".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_ls(Ok(ls_json));

        let res = execute_paseo(&opts, &spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("agent-orphan-99"), "{msg}");
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    #[test]
    fn execute_paseo_contract_pi_isolated_config_db780128_argv_and_dir() {
        let tmp_root = tempfile::tempdir().unwrap();
        let main_root = tmp_root.path();
        let opts = test_options(main_root, false);
        let bee_dir = main_root.join(".bee");
        let dir = mailbox::mailbox_dir(&bee_dir, &opts.job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"n/a"}"#,
        )
        .unwrap();

        let tmp_home = tempfile::tempdir().unwrap();
        let pi_home = tmp_home.path().join(".pi").join("agent");
        std::fs::create_dir_all(&pi_home).unwrap();
        std::fs::write(pi_home.join("auth.json"), r#"{"token":"test-token"}"#).unwrap();

        struct HomeGuard;
        impl Drop for HomeGuard {
            fn drop(&mut self) {
                TEST_PI_HOME.with(|h| *h.borrow_mut() = None);
            }
        }
        let _guard = HomeGuard;
        TEST_PI_HOME.with(|h| *h.borrow_mut() = Some(tmp_home.path().to_path_buf()));

        let pi_iso_spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: None,
            mode: None,
            isolated_config: true,
        };

        let fake1 = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-iso-1\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res1 = execute_paseo(&opts, &pi_iso_spec, &fake1);
        assert!(matches!(res1.outcome, RunOutcome::Result(_)));

        let calls1 = fake1.caller_calls.lock().unwrap();
        let run_call1 = calls1.iter().find(|c| c.first().map(|s| s.as_str()) == Some("run")).unwrap();
        let expected_agent = opts.agent.as_deref().unwrap_or("paseo");
        let expected_dir = main_root.join(".bee").join("runtime").join("pi-agent").join(expected_agent);
        let expected_env_flag = format!("PI_CODING_AGENT_DIR={}", expected_dir.display());
        assert!(run_call1.contains(&expected_env_flag));

        let pi_non_iso_spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: None,
            mode: None,
            isolated_config: false,
        };
        let fake2 = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-iso-2\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let res2 = execute_paseo(&opts, &pi_non_iso_spec, &fake2);
        assert!(matches!(res2.outcome, RunOutcome::Result(_)));
        let calls2 = fake2.caller_calls.lock().unwrap();
        let run_call2 = calls2.iter().find(|c| c.first().map(|s| s.as_str()) == Some("run")).unwrap();
        assert!(!run_call2.iter().any(|arg| arg.contains("PI_CODING_AGENT_DIR")));

        let claude_iso_spec = PaseoSpec {
            provider: "claude".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: true,
        };
        let fake3 = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-iso-3\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );
        let res3 = execute_paseo(&opts, &claude_iso_spec, &fake3);
        assert!(matches!(res3.outcome, RunOutcome::Result(_)));
        let calls3 = fake3.caller_calls.lock().unwrap();
        let run_call3 = calls3.iter().find(|c| c.first().map(|s| s.as_str()) == Some("run")).unwrap();
        assert!(!run_call3.iter().any(|arg| arg.contains("PI_CODING_AGENT_DIR")));
    }

    #[test]
    fn execute_paseo_contract_pi_isolated_config_db780128_missing_auth_refuses() {
        let tmp_root = tempfile::tempdir().unwrap();
        let main_root = tmp_root.path();
        let opts = test_options(main_root, false);

        let tmp_empty_home = tempfile::tempdir().unwrap();
        struct HomeGuard;
        impl Drop for HomeGuard {
            fn drop(&mut self) {
                TEST_PI_HOME.with(|h| *h.borrow_mut() = None);
            }
        }
        let _guard = HomeGuard;
        TEST_PI_HOME.with(|h| *h.borrow_mut() = Some(tmp_empty_home.path().to_path_buf()));

        let pi_iso_spec = PaseoSpec {
            provider: "pi".to_string(),
            model: Some("deepseek-flash".to_string()),
            thinking: None,
            mode: None,
            isolated_config: true,
        };

        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Ok("{\"agentId\":\"agent-fail\"}\n".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        );

        let res = execute_paseo(&opts, &pi_iso_spec, &fake);
        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("FIX: log in with pi once"), "{msg}");
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    fn seed_paseo_result(main_root: &Path, job_id: &str) {
        let dir = mailbox::mailbox_dir(&main_root.join(".bee"), job_id);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("result-1.json"),
            r#"{"status":"done","summary":"ok","files_changed":[],"proof":"test"}"#,
        )
        .unwrap();
    }

    fn fake_timed_out_spawn(ls_json: Value) -> FakePaseoCli {
        FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("paseo timed out after 15s".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_ls(Ok(ls_json.to_string()))
    }

    fn plain_paseo_spec() -> PaseoSpec {
        PaseoSpec {
            provider: "pi".to_string(),
            model: None,
            thinking: None,
            mode: None,
            isolated_config: false,
        }
    }

    fn seeded_paseo_job_agent_id(main_root: &Path, job_id: &str) -> Value {
        let text = std::fs::read_to_string(mailbox::job_path(&main_root.join(".bee"), job_id)).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()
            .get("paseo_agent_id")
            .cloned()
            .unwrap_or(Value::Null)
    }

    #[test]
    fn paseo_spawn_timeout_with_a_live_agent_is_supervised_not_spawn_failed() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        seed_paseo_result(main_root, &opts.job_id);
        let spec = plain_paseo_spec();
        let ls_json = serde_json::json!([{ "id": "agent-timeout-7", "name": "paseo job-1" }]);
        let fake = fake_timed_out_spawn(ls_json);

        let res = execute_paseo(&opts, &spec, &fake);

        assert!(
            matches!(res.outcome, RunOutcome::Result(_)),
            "a spawned agent that timed out on the client must be supervised, got {:?}",
            res.outcome
        );
        assert_eq!(res.pane_id.as_deref(), Some("agent-timeout-7"), "the adopted agent is the run's agent");
        assert_eq!(
            seeded_paseo_job_agent_id(main_root, &opts.job_id),
            Value::String("agent-timeout-7".to_string()),
            "job.json must record the agent the run adopted"
        );
    }

    #[test]
    fn paseo_spawn_timeout_with_no_agent_is_still_spawn_failed() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let spec = plain_paseo_spec();
        let fake = fake_timed_out_spawn(serde_json::json!([]));

        let res = execute_paseo(&opts, &spec, &fake);

        match res.outcome {
            RunOutcome::SpawnFailed(ref msg) => {
                assert!(msg.contains("timed out after 15s"), "{msg}");
            }
            ref other => panic!("expected SpawnFailed, got {other:?}"),
        }
        assert!(res.pane_id.is_none(), "no agent was found, so no agent id may be reported");
    }

    #[test]
    fn paseo_spawn_timeout_ignores_an_agent_with_another_name() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let opts = test_options(main_root, false);
        let spec = plain_paseo_spec();
        let ls_json = serde_json::json!([{ "id": "agent-someone-else", "name": "paseo job-other" }]);
        let fake = fake_timed_out_spawn(ls_json);

        let res = execute_paseo(&opts, &spec, &fake);

        assert!(
            matches!(res.outcome, RunOutcome::SpawnFailed(_)),
            "an agent under another name is not this run's agent, got {:?}",
            res.outcome
        );
    }

    #[test]
    fn paseo_spawn_timeout_looks_up_the_cell_title_the_run_gave() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.cell_id = Some("isw-6".to_string());
        opts.agent = Some("paseo-pi-flash".to_string());
        seed_paseo_result(main_root, &opts.job_id);
        let spec = plain_paseo_spec();
        let ls_json = serde_json::json!([
            { "id": "agent-job-title", "name": "paseo-pi-flash job-1" },
            { "id": "agent-cell-title", "name": "isw-6 paseo-pi-flash" }
        ]);
        let fake = fake_timed_out_spawn(ls_json);

        let res = execute_paseo(&opts, &spec, &fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)), "got {:?}", res.outcome);
        assert_eq!(
            seeded_paseo_job_agent_id(main_root, &opts.job_id),
            Value::String("agent-cell-title".to_string()),
            "the lookup must use the title the run itself gave the agent"
        );
    }

    #[test]
    fn paseo_spawn_timeout_lookup_reads_the_real_ls_item_shape() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.cell_id = Some("isw-6".to_string());
        seed_paseo_result(main_root, &opts.job_id);
        let spec = plain_paseo_spec();
        let ls_json = format!(
            "[desktop] startup line\n{}",
            serde_json::json!([
                {
                    "id": "agent-real-item",
                    "shortId": "agent-r",
                    "name": "isw-6 paseo",
                    "provider": "pi/deepseek-flash",
                    "thinking": "auto",
                    "status": "running",
                    "cwd": "/work/repo",
                    "created": "1 minutes ago"
                },
                {
                    "id": "agent-archived",
                    "shortId": "agent-a",
                    "name": "isw-6 paseo",
                    "provider": "pi",
                    "thinking": "auto",
                    "status": "archived",
                    "cwd": "/work/repo",
                    "created": "2 minutes ago"
                },
                {
                    "id": "agent-untitled",
                    "shortId": "agent-u",
                    "name": "-",
                    "provider": "pi",
                    "thinking": "auto",
                    "status": "running",
                    "cwd": "/work/repo",
                    "created": "3 minutes ago"
                }
            ])
        );
        let fake = FakePaseoCli::new(
            Ok("0.12.0\n".to_string()),
            Err("paseo timed out after 15s".to_string()),
            Ok("{\"Status\":\"running\"}\n".to_string()),
            Ok("archived\n".to_string()),
        )
        .with_ls(Ok(ls_json));

        let res = execute_paseo(&opts, &spec, &fake);

        assert!(matches!(res.outcome, RunOutcome::Result(_)), "got {:?}", res.outcome);
        assert_eq!(
            seeded_paseo_job_agent_id(main_root, &opts.job_id),
            Value::String("agent-real-item".to_string()),
            "the live name field of a running agent is the one adopted"
        );
    }

    #[test]
    fn paseo_spawn_timeout_adopted_agent_envelope_carries_no_retryable() {
        let tmp = tempfile::tempdir().unwrap();
        let main_root = tmp.path();
        let mut opts = test_options(main_root, false);
        opts.cell_id = Some("isw-6".to_string());
        seed_paseo_result(main_root, &opts.job_id);
        let spec = plain_paseo_spec();
        let ls_json = serde_json::json!([{ "id": "agent-timeout-9", "name": "isw-6 paseo" }]);
        let fake = fake_timed_out_spawn(ls_json);

        let res = execute_paseo(&opts, &spec, &fake);
        let envelope = result_envelope(&opts, &res, "paseo", None);

        assert_ne!(
            envelope.get("outcome").and_then(Value::as_str),
            Some("spawn_failed"),
            "a live agent must never be reported spawn_failed: {envelope}"
        );
        assert_ne!(
            envelope.get("retryable"),
            Some(&Value::Bool(true)),
            "no retry may be invited while the agent runs: {envelope}"
        );
    }

    #[test]
    fn fpn3_a_claude_transcript_with_known_rows_sums_to_the_expected_usage_with_null_cost() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("known.jsonl");
        let row = |req: Option<&str>, model: &str, i: u64, o: u64, cw: u64, cr: u64| {
            let mut ev = serde_json::json!({"type":"assistant","message":{"model":model,"usage":{"input_tokens":i,"output_tokens":o,"cache_creation_input_tokens":cw,"cache_read_input_tokens":cr}}});
            if let Some(r) = req {
                ev["requestId"] = Value::from(r);
            }
            ev.to_string()
        };
        let lines = [
            serde_json::json!({"type":"user","message":{"content":"go"}}).to_string(),
            row(Some("req-a"), "claude-opus", 100, 1, 0, 0),
            row(Some("req-a"), "claude-opus", 100, 40, 200, 1000),
            row(Some("req-b"), "claude-haiku", 7, 3, 5, 11),
            row(Some("req-s"), "<synthetic>", 999, 999, 999, 999),
        ];
        std::fs::write(&path, lines.join("\n")).unwrap();
        let usage = Value::Object(claude_transcript_usage(&path).unwrap());
        assert_eq!(
            usage,
            serde_json::json!({"input":107,"output":43,"cache_read":1011,"cache_write":205,"total_tokens":1366,"cost_usd":null,"cost_basis":"subscription","source":"claude-transcript"})
        );

        let tmp_bee = tmp.path().join(".bee");
        let job_file = usage_job(&tmp_bee, "job-fpn3-sum");
        let root = tmp.path().join("projects");
        std::fs::create_dir_all(root.join("-repo")).unwrap();
        std::fs::copy(&path, root.join("-repo").join("sess-fpn3.jsonl")).unwrap();
        write_job_usage(&tmp_bee, "job-fpn3-sum", claude_session_usage("sess-fpn3", &root));
        let job = read_job(&job_file);
        assert_eq!(job["usage"]["total_tokens"], 1366);
        assert!(job["usage"]["cost_usd"].is_null(), "{job}");
        assert!(job.get("usage_unavailable").is_none(), "{job}");
    }

    #[test]
    fn fpn3_every_job_writer_without_role_writes_role_null() {
        let tmp = tempfile::tempdir().unwrap();
        let parsed = parse_options(&["--task", "t", "--main-root", tmp.path().to_str().unwrap(), "--role", "  "]).unwrap();
        assert_eq!(parsed.role, None);
        let bee_dir = tmp.path().join(".bee");
        let role_of = |job_id: &str| {
            let job = read_job(&mailbox::job_path(&bee_dir, job_id));
            assert!(job.as_object().unwrap().contains_key("role"), "{job}");
            job["role"].clone()
        };
        let mut opts = test_options(tmp.path(), true);
        assert_eq!(opts.role, None);
        opts.job_id = "job-fpn3-new".to_string();
        execute_new(&opts, &PanicHerdr);
        assert_eq!(role_of("job-fpn3-new"), Value::Null);
        opts.job_id = "job-fpn3-nopane".to_string();
        execute_no_pane(&opts);
        assert_eq!(role_of("job-fpn3-nopane"), Value::Null);
        opts.job_id = "job-fpn3-cs".to_string();
        execute_claude_session_paced(&opts, &claude_session_spec(), &FakeClaudeCli::new(FakeClaudeCli::listing("working", "busy")), Duration::from_millis(1), 1);
        assert_eq!(role_of("job-fpn3-cs"), Value::Null);
        opts.job_id = "job-fpn3-paseo".to_string();
        let spec = PaseoSpec { provider: "claude".to_string(), model: None, thinking: None, mode: None, isolated_config: false };
        execute_paseo(&opts, &spec, &inspect_fake("{}"));
        assert_eq!(role_of("job-fpn3-paseo"), Value::Null);
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests_no_pane;


