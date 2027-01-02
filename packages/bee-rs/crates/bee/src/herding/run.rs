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
pub(super) fn shell_single_quote(value: &str) -> String {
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

fn read_cell_record(main_root: &Path, cell_id: &str) -> Option<Value> {
    let path = main_root.join(".bee").join("cells").join(format!("{cell_id}.json"));
    match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(cell) => Some(cell),
        _ => None,
    }
}

fn planned_session_name(opts: &Options) -> String {
    let cell = opts.cell_id.as_deref().and_then(|id| read_cell_record(&opts.main_root, id));
    let field = |key: &str| cell.as_ref().and_then(|c| c.get(key)).and_then(Value::as_str);
    cs::session_name(
        opts.cell_id.as_deref(),
        opts.seat.as_deref(),
        opts.role.as_deref().or_else(|| field("role")),
        opts.feature.as_deref(),
        field("title"),
        &opts.job_id,
    )
}

fn resolve_job_feature(main_root: &Path, flag: Option<&str>, cell_id: Option<&str>) -> Option<String> {
    let clean = |f: &str| Some(f.trim().to_string()).filter(|f| !f.is_empty());
    flag.and_then(clean)
        .or_else(|| {
            read_cell_record(main_root, cell_id?)?.get("feature").and_then(Value::as_str).and_then(clean)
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
    let installed = crate::hooks::installed_hook_names(main_root);
    if !installed.iter().any(|name| name == "worker-guard") {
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
        .any(|command| {
            command.contains("hook worker-guard")
                || (command.contains("hook pre-tool") && installed.iter().any(|name| name == "pre-tool"))
        });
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
    let argv = paseo::run_argv(
        spec,
        &opts.job_id,
        &opts.cwd.display().to_string(),
        &env_pairs,
        &pointer,
        agent_name,
        opts.cell_id.as_deref(),
        workspace.as_deref(),
        &planned_session_name(opts),
    );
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
    let started_at = record_dispatch(&opts.main_root, opts, kind, &agent_id);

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

    let res = ExecResult { outcome, pane_id: Some(agent_id.clone()), closed_pane };
    record_outcome(&opts.main_root, opts, &agent_id, &started_at, &res);
    res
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

    let planned_name = planned_session_name(opts);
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
    let started_at = record_dispatch(&opts.main_root, opts, "claude-session", &session_id);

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
    let res = ExecResult { outcome, pane_id: Some(session_id.clone()), closed_pane: closed };
    record_outcome(&opts.main_root, opts, &session_id, &started_at, &res);
    res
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
    let started_at = record_dispatch(&opts.main_root, opts, kind, &agent_id);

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

    let res = ExecResult { outcome, pane_id: Some(agent_id.clone()), closed_pane };
    record_outcome(&opts.main_root, opts, &agent_id, &started_at, &res);
    res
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

fn pi_home_dir() -> PathBuf {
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

fn cell_settle_floor(main_root: &Path, cell_id: &str, proof_res: &str, reason: &str) -> Option<&'static str> {
    let cell_path = main_root.join(".bee").join("cells").join(format!("{cell_id}.json"));
    let raw = std::fs::read_to_string(&cell_path).ok()?;
    let cell: Value = serde_json::from_str(&raw).ok()?;
    let feature = cell.get("feature").and_then(Value::as_str).unwrap_or("");
    let class = crate::verbs::plan_group::route_class(main_root, feature);
    let floor = crate::verbs::cells::cell_proof_floor(&cell, class.as_deref())?;
    if crate::verbs::cells::proof_clears_floor(main_root, Some(feature), floor, proof_res, reason) {
        None
    } else {
        Some(floor)
    }
}

fn settle_hint(main_root: &Path, cell_id: &str, job_id: &str, outcome: &RunOutcome, refusal: &str) -> String {
    let Some((proof_res, reason)) = green_proof(outcome) else {
        let cmd = settle_command(cell_id, job_id, "<the result that the check showed>", refusal);
        return format!("the job reports no green proof result: the cell stays open, and you may end with unverified and the list of what is missing\nonly after a check ran and passed: `{cmd}`");
    };
    match cell_settle_floor(main_root, cell_id, &proof_res, &reason) {
        Some(floor) => {
            let cmd = settle_command(cell_id, job_id, floor, refusal);
            let evidence = floor_evidence_label(floor);
            format!("the job proof is weaker than the floor {floor}: the cell stays open, and you may end with unverified and the list of what is missing\nonly with {evidence}: `{cmd}`")
        }
        None => format!("settle with `{}`", settle_command(cell_id, job_id, &proof_res, refusal)),
    }
}

fn green_proof(outcome: &RunOutcome) -> Option<(String, String)> {
    let RunOutcome::Result(r) = outcome else {
        return None;
    };
    crate::verbs::cells::parse_tests_proof(&r.proof)
        .map(|(_, res, reason)| (res, reason))
        .filter(|(res, _)| crate::verbs::cells::PROOF_RESULT_VALUES.contains(&res.as_str()))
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
    let cell = std::fs::read_to_string(&cell_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let feature = cell.as_ref().and_then(|v| v.get("feature").and_then(Value::as_str)).map(str::to_string);
    let history_root = crate::verbs::cells::commit_trailer_history_root(&opts.main_root, feature.as_deref());
    let has_commit = crate::verbs::cells::commit_trailer_present(&history_root, cell_id)
        || crate::verbs::cells::commit_trailer_present(&opts.cwd, cell_id);
    let tester_without_file = r.files_changed.is_empty() && cell.as_ref().is_some_and(crate::verbs::cells::is_tester_cell);
    if !has_commit && !tester_without_file {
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
                    eprintln!(
                        "bee herding run: worker reported success for cell \"{cell_id}\" without capping it — the cap refused: {refusal}\n{}",
                        settle_hint(&opts.main_root, cell_id, &opts.job_id, &result.outcome, &refusal)
                    );
                    ExitCode::FAILURE
                }
                PostflightCapResult::Uncapped => {
                    eprintln!(
                        "bee herding run: worker reported success for cell \"{cell_id}\" without capping it — {}",
                        settle_hint(&opts.main_root, cell_id, &opts.job_id, &result.outcome, "")
                    );
                    ExitCode::FAILURE
                }
            }
        }
        PostflightCapAction::Proceed => exit_code_for(&result.outcome),
    };
    emit_result(&opts, &result, transport_name, transcript.as_ref());
    if let Some(cell_id) = opts.cell_id.as_deref().filter(|_| !opts.dry_run) {
        for line in super::rounds::run_lines(&opts.main_root, cell_id) {
            eprintln!("{line}");
        }
    }
    exit
}

#[cfg(test)]
mod resume_tests;
