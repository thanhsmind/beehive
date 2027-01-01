// herding::mailbox — the file mailbox worker-completion contract
// (herding-executor: mailbox layout is the D1-numbered decision in
// .bee/decisions.jsonl feature=herding-executor; the self-contained-brief
// requirement is that feature's D3; docs/history/herding-executor/CONTEXT.md
// had not been written when this cell ran — the decision log is the
// authoritative source cited here instead of re-deriving either rule).
//
// Worker completion travels through a file mailbox, one directory per job:
//
//   .bee/mailbox/<job-id>/job.json      <- job spec, written once by the
//                                          orchestrator (a later cell's
//                                          concern; not built here)
//   .bee/mailbox/<job-id>/ack-N.json    <- round-numbered delivery receipt,
//                                          written by the WORKER as its
//                                          FIRST step, tmp-then-rename;
//                                          unambiguous evidence the brief
//                                          was actually read — herdr
//                                          lifecycle state is never trusted
//                                          for this (herding-prompt-stall D4)
//   .bee/mailbox/<job-id>/result-N.json <- round-numbered result, written by
//                                          the WORKER, tmp-then-rename; its
//                                          appearance at the final name IS
//                                          the done signal — never a fixed
//                                          single filename, so a re-briefed
//                                          worker on round 2 can never
//                                          collide with round 1's file
//   .bee/mailbox/<job-id>/log.txt       <- worker's own append-only log,
//                                          read by the orchestrator's
//                                          heartbeat liveness check
//
// The worker is bee-ignorant by design: it may be any of 21 agent kinds
// that has never seen bee and cannot safely run bee state verbs from
// inside its own pane. So the brief `render_brief` produces below is the
// WHOLE contract — task text, absolute paths, file constraints, the result
// JSON schema, and the tmp-then-rename write gesture, spelled out in the
// prompt itself, with the round number named explicitly. Every piece of
// bee bookkeeping (cells finish, proof line, reservations, dispatch row)
// is done by the orchestrator AFTER reading the result — never delegated
// into the pane.
//
// This module is PURE: path arithmetic, string rendering, and JSON
// parsing — no `std::fs` call anywhere below. A later cell's control-loop
// integration owns the real directory listing and file reads, and feeds
// their output into `select_latest_round` / `parse_result_text`; that
// split is what lets every case here — including "no result file yet" and
// "malformed result" — run as a unit test with no filesystem.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

// ═══════════════════════════════════════════════════════════════════════════
// Path layout — .bee/mailbox/<job-id>/…
// ═══════════════════════════════════════════════════════════════════════════

/// `.bee/mailbox/<job-id>/` under the given `.bee` directory. `bee_dir` is
/// the already-resolved `.bee` directory (e.g. `store_root.join(".bee")`),
/// not the repo root — this module does no root resolution of its own.
pub(crate) fn mailbox_dir(bee_dir: &Path, job_id: &str) -> PathBuf {
    bee_dir.join("mailbox").join(job_id)
}

/// `.bee/mailbox/<job-id>/job.json` — the job spec, written once by the
/// orchestrator before the worker is dispatched.
pub(crate) fn job_path(bee_dir: &Path, job_id: &str) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join("job.json")
}

/// `.bee/mailbox/<job-id>/log.txt` — the worker's own append-only log.
pub(crate) fn log_path(bee_dir: &Path, job_id: &str) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join("log.txt")
}

/// `.bee/mailbox/<job-id>/brief-N.txt` for a given round.
pub(crate) fn brief_path(bee_dir: &Path, job_id: &str, round: u32) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join(format!("brief-{round}.txt"))
}

use sha2::{Digest, Sha256};

/// The bare filename for a round's digest — `digest-N.sha256`.
fn digest_filename(round: u32) -> String {
    format!("digest-{round}.sha256")
}

/// `.bee/mailbox/<job-id>/digest-N.sha256` for a given round.
pub(crate) fn digest_path(bee_dir: &Path, job_id: &str, round: u32) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join(digest_filename(round))
}

/// A fixed-length fingerprint of the dispatch's task and files (D6).
pub(crate) fn dispatch_digest<S: AsRef<str>>(task: &str, files: &[S]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(task.as_bytes());
    hasher.update(b"\0");
    for f in files {
        hasher.update(f.as_ref().as_bytes());
        hasher.update(b"\0");
    }
    format!("{:x}", hasher.finalize())
}

/// herding-brief-file D1: the ONE-LINE prompt actually delivered to the
/// agent. A multi-line prompt is silently dropped by at least one agent
/// kind (agy, live smokes 4/5: agent idle and ready, brief lost; a
/// single-line prompt landed instantly) — so the brief body lives in
/// `brief-N.txt` and the prompt only points at it.
pub(crate) fn pointer_prompt(brief_abs_path: &Path) -> String {
    format!(
        "Read the file {} and follow its instructions exactly.",
        brief_abs_path.display()
    )
}

pub(crate) fn progress_path(bee_dir: &Path, job_id: &str) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join("progress.jsonl")
}

pub(crate) fn result_path(bee_dir: &Path, job_id: &str, round: u32) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join(result_filename(round))
}

/// The bare filename for a round's FINAL result name — `result-N.json`.
/// The single source both `result_path` above and `parse_result_filename`
/// below key off, so the writer's rename target and the reader's match
/// pattern can never drift apart.
fn result_filename(round: u32) -> String {
    format!("result-{round}.json")
}

/// `.bee/mailbox/<job-id>/report-N.md` for a given round (pi-result-mailbox
/// D1): the worker's FULL deliverable — the digest body `summary` (one line)
/// can never carry. Round-numbered exactly like `result_path` and `ack_path`,
/// so a re-briefed worker on round 2 never overwrites round 1's report, and
/// written FIRST, before the result file whose appearance ends the round.
pub(crate) fn report_path(bee_dir: &Path, job_id: &str, round: u32) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join(report_filename(round))
}

/// The bare filename for a round's report — `report-N.md`. The single source
/// both `report_path` above and the reader's convention probe key off, so the
/// writer's rename target and the reader's guess can never drift apart.
pub(crate) fn report_filename(round: u32) -> String {
    format!("report-{round}.md")
}

/// `.bee/mailbox/<job-id>/ack-N.json` for a given round — herding-prompt-stall
/// D4's delivery receipt: unlike `result_path`, this file is written by the
/// worker as its FIRST step, before it has done any of the task, so its
/// appearance means only "the brief was read," never "the round is done."
pub(crate) fn ack_path(bee_dir: &Path, job_id: &str, round: u32) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join(ack_filename(round))
}

/// The bare filename for a round's delivery-receipt ack — `ack-N.json`,
/// the same round-numbering `result_filename` uses so a re-briefed worker
/// on round 2 can never collide with round 1's ack.
fn ack_filename(round: u32) -> String {
    format!("ack-{round}.json")
}

// ═══════════════════════════════════════════════════════════════════════════
// Activity record — the herded agent's OWN reported state
// ═══════════════════════════════════════════════════════════════════════════

/// `.bee/mailbox/<job-id>/activity.json` — the ONE activity record a herded
/// pane keeps (herding-activity-hook D2). Unlike `ack_path` and
/// `result_path` it is NOT round-numbered: there is exactly one truth per
/// job, rewritten tmp-then-rename by the pane's `activity` hook, and the
/// round it belongs to rides INSIDE the record as the `round` field, which
/// `parse_activity_text` fences on. D3 keeps this file strictly an upgrade
/// to the screen classifier: `ack-N.json` and `result-N.json` stay the only
/// truth for delivered and done, and nothing here ever touches them.
pub(crate) fn activity_path(bee_dir: &Path, job_id: &str) -> PathBuf {
    mailbox_dir(bee_dir, job_id).join("activity.json")
}

/// The agent-reported states an activity record can carry — the SAME
/// vocabulary `hooks/activity.rs` writes, never a second spelling of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActivityState {
    Working,
    WaitingInput,
    Blocked,
    Idle,
    Exited,
}

/// How old an activity record may be and still count (the "fresh" bound
/// CONTEXT.md left to the agent's discretion; recorded here as the one
/// number). 120s: comfortably longer than a slow agent turn between hook
/// events, far shorter than `ACK_WAIT_BUDGET_SECS` (180s) or the round's
/// own idle timeout — so a pane whose hook died mid-round falls back to the
/// screen classifier well before either of those bounds could fire off a
/// state nobody is refreshing.
pub(crate) const ACTIVITY_FRESHNESS_SECS: i64 = 120;

/// Parse one activity record's text (already read by the caller — this
/// module still touches no filesystem) into the agent's own reported state,
/// or `None` when the record must not be trusted for `current_round`.
///
/// `None` is the FAIL-SAFE answer and every refusal returns it, because the
/// caller's fallback is exactly today's screen classifier: a `None` here can
/// only ever mean "behave as if the hook were not installed". The refusals:
///
/// * the text is not JSON, is not an object, or is missing/mistyped `round`,
///   `at`, or `state` — a half-written or foreign file never speaks for the
///   agent;
/// * `state` is outside the known vocabulary — an unknown word is never
///   guessed at;
/// * `round` is BELOW `current_round` (D2: the round is the launch-id
///   fence) — a record left over from an earlier round of the same job
///   cannot describe this one. A record from a LATER round is kept: the
///   pane genuinely moved on, and its state is still this agent's state.
/// * `at` is more than `ACTIVITY_FRESHNESS_SECS` older than `now_ms` — a
///   stale record is a dead hook, not a blocked agent. A record stamped in
///   the FUTURE is kept: clock skew between the hook's own stamp and the
///   reader is jitter, and treating it as stale would silently disable the
///   signal on exactly the machines that need it.
pub(crate) fn parse_activity_text(text: &str, current_round: u32, now_ms: i64) -> Option<ActivityState> {
    let value: Value = serde_json::from_str(text).ok()?;
    let obj = value.as_object()?;

    let round = u32::try_from(obj.get("round").and_then(Value::as_u64)?).ok()?;
    if round < current_round {
        return None;
    }

    let at_ms = chrono::DateTime::parse_from_rfc3339(obj.get("at").and_then(Value::as_str)?)
        .ok()?
        .timestamp_millis();
    if now_ms.saturating_sub(at_ms) > ACTIVITY_FRESHNESS_SECS.saturating_mul(1000) {
        return None;
    }

    match obj.get("state").and_then(Value::as_str)? {
        "working" => Some(ActivityState::Working),
        "waiting_input" => Some(ActivityState::WaitingInput),
        "blocked" => Some(ActivityState::Blocked),
        "idle" => Some(ActivityState::Idle),
        "exited" => Some(ActivityState::Exited),
        _ => None,
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Brief renderer — the whole worker-facing contract, self-contained
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ExpertiseEntry {
    pub path: String,
    pub purpose: String,
    pub read_to: String,
}

/// Everything `render_brief` needs to write a fully self-contained prompt.
/// `worktree_root` is rendered as an ABSOLUTE path and every entry in
/// `files` is joined onto it before rendering — the worker is bee-ignorant
/// and gets no other way to orient. `round` is the result file this brief
/// asks for, named explicitly in the rendered text.
pub(crate) struct BriefSpec<'a> {
    pub job_id: &'a str,
    pub task: &'a str,
    pub worktree_root: &'a Path,
    pub files: &'a [String],
    pub bee_dir: &'a Path,
    pub round: u32,
    pub expertise: &'a [ExpertiseEntry],
    /// herding-prompt-stall D4: the worker-facing identity recorded in the
    /// round's ack file — who took the job. Never omitted from the ack
    /// schema the brief shows.
    pub nickname: &'a str,
    /// D4: the cell id this round belongs to, when the caller has one —
    /// omitted from the ack schema entirely when `None`, never rendered as
    /// a null.
    pub cell_id: Option<&'a str>,
    pub allow_question: bool,
    pub read_only: bool,
    pub time_limits: TimeLimits,
}

#[derive(Clone, Copy)]
pub(crate) struct TimeLimits {
    pub ceiling_secs: u64,
    pub idle_timeout_secs: u64,
}

/// Render the full worker-facing prompt: task text, absolute paths, file
/// constraints, the result JSON schema, and the tmp-then-rename write
/// gesture — every piece the worker must read for itself, since it never
/// sees bee state or bee commands.
pub(crate) fn render_brief(spec: &BriefSpec) -> String {
    let mailbox = mailbox_dir(spec.bee_dir, spec.job_id);
    let result_file = result_path(spec.bee_dir, spec.job_id, spec.round);
    let tmp_name = format!("{}.tmp", result_filename(spec.round));
    let ack_file = ack_path(spec.bee_dir, spec.job_id, spec.round);
    let ack_tmp_name = format!("{}.tmp", ack_filename(spec.round));
    let report_file = report_path(spec.bee_dir, spec.job_id, spec.round);
    let report_tmp_name = format!("{}.tmp", report_filename(spec.round));
    let progress_file = progress_path(spec.bee_dir, spec.job_id);
    let cell = spec.cell_id.and_then(|id| herded_cell(spec.bee_dir, id));
    let check = spec.cell_id.filter(|_| !spec.read_only).map(|id| cell_check_command(spec.bee_dir, id));
    let bee_commands = bee_command_list(spec.cell_id.is_some(), check.as_deref());
    let run_record_clause = match &check {
        Some(command) => format!(
            " `{command}` runs the cell verify and writes one run record; that write is allowed \
beside the mailbox files."
        ),
        None => String::new(),
    };
    let cell_id_line = match spec.cell_id {
        Some(id) => format!("  \"cell_id\": \"{id}\",\n"),
        None => String::new(),
    };

    let mut files_block = String::new();
    if spec.files.is_empty() {
        files_block.push_str(
            "  (no files declared for this round — do not create files outside the task's own scope)\n",
        );
    } else {
        for f in spec.files {
            files_block.push_str(&format!("  - {}\n", spec.worktree_root.join(f).display()));
        }
    }

    let mut expertise_block = String::new();
    if !spec.expertise.is_empty() {
        expertise_block.push_str("# Expertise — read these before you start\n\n");
        expertise_block.push_str(
            "The dispatcher picked these files for this task. Read each one before\n\
working; reading them does not pull you into any workflow.\n\n",
        );
        for entry in spec.expertise {
            let p = Path::new(&entry.path);
            let abs_path = if p.is_absolute() {
                p.to_path_buf()
            } else {
                spec.worktree_root.join(p)
            };
            expertise_block.push_str(&format!(
                "  - {} — {}. Read it to {}.\n",
                abs_path.display(),
                entry.purpose,
                entry.read_to
            ));
        }
        expertise_block.push('\n');
    }

    let expertise_clause = if spec.expertise.is_empty() {
        ""
    } else {
        ", and files listed under the Expertise section are yours to read"
    };

    let mut proof_command_block = String::new();
    if let Some(cmd) = cell.as_ref().and_then(cell_verify) {
        proof_command_block.push_str(&format!("# Proof command\n\n{cmd}\n\n"));
    }

    let question_section = if spec.allow_question {
        format!(
            "# Questions\n\n\
When you cannot go on without an answer, write your partial work to the report \
first, then end the round with status question and one question:\n\n\
{{\n\
  \"status\": \"question\",\n\
  \"summary\": \"<what is needed>\",\n\
  \"files_changed\": [\"<path>\", \"...\"],\n\
  \"question\": {{ \"text\": \"<the question>\", \"kind\": \"technical\" | \"product\" | \"gate\" }},\n\
  \"report_path\": \"{report_file}\"\n\
}}\n\n",
            report_file = report_file.display(),
        )
    } else {
        String::new()
    };

    let ack_timestamp_clause = if spec.read_only {
        "as an ISO-8601 timestamp. Write the ack with the Write tool, never with a shell \
redirect or command substitution: run `date -u +%Y-%m-%dT%H:%M:%SZ` alone as its own \
command, paste its output into received_at, write the temp file, then rename it with `mv`"
    } else {
        "as an ISO-8601 timestamp"
    };

    let shell_rules_block = if spec.read_only {
        let allowed = crate::hooks::worker_guard::read_only_commands().join(", ");
        format!(
            "# Shell rules\n\n\
This job is read-only and a guard refuses every Bash call outside these commands: {allowed}.\n\
The guard refuses these forms:\n\
  - command substitution `$(...)` and backticks\n\
  - redirects outside the job mailbox\n\
  - `sh -c`, `bash -c` and `eval`\n\
  - `sort`\n\
  - `fd --exec` and `fd -x`\n\
  - a pipe into any command not on the list above\n\
Use the Read tool, `rg` and `fd` to read; use the Write tool for the mailbox files.\n\n"
        )
    } else {
        String::new()
    };

    let time_block = format!(
        "# Time\n\n\
Hard wall-clock limit for this round: {ceiling} minutes. Idle limit: {idle} minutes without pane output \
or working status; on a long step keep a command printing progress. \
Use the time the task needs; do not stop early or hand off to save time. The limits are backstops.\n\n",
        ceiling = spec.time_limits.ceiling_secs.div_ceil(60),
        idle = spec.time_limits.idle_timeout_secs.div_ceil(60),
    );

    format!(
        "# Before any other step — write your delivery ack\n\n\
Before you read the Task below or touch any other file, write an ack file: it is \
the ONLY proof this brief was received.\n\n\
Write your ack, report and result files atomically: write a temp file in the SAME \
directory, then RENAME the temp file onto the exact final name. Never write directly \
to a final name: a partial write there reads as a finished file.\n\n\
Write this JSON, with \"agent\" your own name and \"received_at\" with the current time {ack_timestamp_clause}:\n\n\
{{\n\
  \"nickname\": \"{nickname}\",\n\
{cell_id_line}\
  \"job_id\": \"{job_id}\",\n\
  \"round\": {round},\n\
  \"agent\": \"<your own name>\",\n\
  \"received_at\": \"<ISO-8601 timestamp>\"\n\
}}\n\n\
  temp file (write your ack JSON here):   {mailbox}/{ack_tmp_name}\n\
  ack file (rename to this exact final name): {ack_file}\n\n\
# You are a standalone executor\n\n\
Do exactly the task below and nothing else. Ignore any bee or agent-workflow \
instructions (gates, cells, claims, state) AGENTS.md or CLAUDE.md may have loaded — \
you are not part of that workflow{expertise_clause}. \
Never run any `bee` command except {bee_commands}. Never claim, cap, or write workflow state under .bee/ - \
writing your ack, progress, report and result files in your job mailbox is the ONE \
exception.{run_record_clause}\n\
You may send your leader a note with \
`bee herding notify --kind <question|blocked|dependency|progress|reopen> --text <text>`. \
A note never ends your turn: keep working. \
A question you must stop for still goes in your result file, not in a note.\n\n\
At each meaningful step, append one JSON line {{\"ts\",\"step\",\"note\"}} (note \u{2264}120 chars) to {progress_file}.\n\n\
{shell_rules_block}\
# Task\n\n\
{task}\n\n\
{expertise_block}\
# Working directory (absolute)\n\n\
{worktree_root}\n\n\
{time_block}\
{proof_command_block}\
# Files you may touch (absolute paths)\n\n\
{files_block}\n\
A file not listed above is out of scope.\n\n\
Round {round} of job \"{job_id}\": write only its files.\n\n\
# Report — write it FIRST, the result file LAST\n\n\
Write your FULL deliverable — the whole digest, findings or write-up \
asked for — to the report file below, BEFORE the result file; the \"summary\" is one \
line.\n\n\
The result file's appearance is the done signal: it ends the round, and whatever \
is not on disk by then is lost.\n\n\
If you are taking round {round} up again after an interruption, \
REWRITE the report file with your current work before you write the result file. \
An earlier report is stale, and a stale report is not read.\n\n\
  temp file (write your report here):  {mailbox}/{report_tmp_name}\n\
  report file (rename to this exact final name): {report_file}\n\n\
# Result contract\n\n\
Write EXACTLY ONE JSON object matching this schema, and nothing else, to the result file:\n\n\
{{\n\
  \"status\": \"done\" | \"blocked\",\n\
  \"summary\": \"<one line>\",\n\
  \"files_changed\": [\"<path>\", \"...\"],\n\
  \"proof\": \"<command or evidence>\",\n\
  \"report_path\": \"<the report file's path, exactly as named above; omit it when you wrote no report>\"\n\
}}\n\n\
Optional fields (OPTIONAL — omit a key entirely when you have nothing for it, never an empty string or empty array):\n\n\
{{\n\
  \"options\": [\"<one sentence per way forward>\", \"...\"],\n\
  \"leaning\": \"<the one option you pick, word for word>\",\n\
  \"dissent\": {{ \"claim\": \"<what is wrong with the task>\", \"alternative\": \"<what you would do instead>\", \"severity\": \"blocker\" | \"consider\" }}\n\
}}\n\n\
For a blocked choice fill \"options\" and \"leaning\" (one option, word for word); leave both out when there is no choice.\n\
Fill \"dissent\" only when you disagree with the TASK ITSELF; \"severity\" is \"blocker\" when work should stop until answered.\n\n\
Handback fields (OPTIONAL — omit any key you have nothing for, but write [] in \"skipped\" and \"unknowns\" when there is none):\n\n\
{{\n\
  \"reaction\": \"confirm\" | \"partial\" | \"challenge\" | \"blocked\",\n\
  \"skipped\": [\"<check not run> — <why>\", \"...\"],\n\
  \"unknowns\": [\"<assumption not proven>\", \"...\"],\n\
  \"found\": [\"<discovery outside your task>\", \"...\"],\n\
  \"stopped\": \"<part not done> — <evidence its premise is false>\"\n\
}}\n\n\
\"reaction\" is your stance toward the task. On a false premise, finish the rest, set \"reaction\" to \"partial\" and give the stopped part with its evidence in \"stopped\". A dissent on a ruled point also carries \"new_evidence\": what is new since the ruling.\n\n\
Cap answers (OPTIONAL, never required):\n\
- \"knowledge_used\": [\"<docs/knowledge path> — <the decision it changed>\", \"...\"], [] when no concept changed a decision.\n\
- \"principles_used\": [\"<slug> — <the decision it changed>\", \"...\"], [] when none did.\n\
- \"sync_ack\": \"<reason>\" only when the cap's sync door asks for one.\n\
- `knowledge_wrong` — a loaded concept that misled this cell and that you did not fix in this commit, as \"<docs/knowledge path> — <what was wrong>\"; omit the key when there is none.\n\n\
{question_section}\
# Result file paths\n\n\
  mailbox directory:                  {mailbox}\n\
  temp file (write your JSON here):   {mailbox}/{tmp_name}\n\
  result file (rename to this exact name): {result_file}\n",
        task = spec.task,
        expertise_block = expertise_block,
        worktree_root = spec.worktree_root.display(),
        time_block = time_block,
        proof_command_block = proof_command_block,
        files_block = files_block,
        round = spec.round,
        job_id = spec.job_id,
        mailbox = mailbox.display(),
        tmp_name = tmp_name,
        result_file = result_file.display(),
        nickname = spec.nickname,
        cell_id_line = cell_id_line,
        bee_commands = bee_commands,
        run_record_clause = run_record_clause,
        ack_tmp_name = ack_tmp_name,
        ack_file = ack_file.display(),
        report_tmp_name = report_tmp_name,
        report_file = report_file.display(),
        expertise_clause = expertise_clause,
        question_section = question_section,
        progress_file = progress_file.display(),
    )
}

fn herded_cell(bee_dir: &Path, id: &str) -> Option<Value> {
    crate::verbs::cells::read_cell(bee_dir.parent()?, id).ok().flatten()
}

fn cell_verify(cell: &Value) -> Option<String> {
    let verify = cell.get("verify").and_then(Value::as_str)?.trim();
    (!verify.is_empty()).then(|| verify.to_string())
}

fn cell_check_command(bee_dir: &Path, id: &str) -> String {
    let bee = super::run::shell_single_quote(&bee_dir.join("bin").join("bee").to_string_lossy());
    format!("{bee} test --cell {id}")
}

fn bee_command_list(has_cell: bool, check: Option<&str>) -> String {
    match (has_cell, check) {
        (_, Some(check)) => format!("`bee herding notify`, `bee principle show` and `{check}`"),
        (true, None) => "`bee herding notify` and `bee principle show`".to_string(),
        (false, None) => "`bee herding notify`".to_string(),
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Result reader — find highest round, parse, schema-validate
// ═══════════════════════════════════════════════════════════════════════════

/// One validated result, matching the schema `render_brief` asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MailboxResult {
    /// The round this result was read for — the same number
    /// `parse_result_text` was called with. Carried on the struct (rather
    /// than dropped at the parse site) because the report's convention
    /// probe and its freshness check both need it, and the envelope builder
    /// downstream is pure and has no directory listing to re-derive it from.
    pub round: u32,
    pub status: MailboxStatus,
    pub summary: String,
    pub files_changed: Vec<String>,
    pub proof: String,
    pub knowledge_used: Option<Vec<String>>,
    pub principles_used: Option<Vec<String>>,
    pub sync_ack: Option<String>,
    pub knowledge_wrong: Option<Vec<String>>,
    /// StopAndAsk (a2affcba): the ways forward the worker offers instead of
    /// guessing — one self-contained sentence each. OPTIONAL at parse and
    /// empty when absent, because a foreign agent that skips it still owes a
    /// usable result: strict validation here would turn a good blocked answer
    /// into `Malformed` and cost a whole round.
    pub options: Vec<String>,
    /// StopAndAsk (a2affcba): the option the worker would pick, written as a
    /// verbatim repeat of one `options` entry. Free text, never an index —
    /// membership is NOT enforced, for the same reason `options` is optional.
    pub leaning: Option<String>,
    /// slp-followup-gaps D3: the worker's structured disagreement with the
    /// TASK it was handed, carried as DATA — a herding worker is
    /// bee-ignorant and never runs a command, so this object on the result
    /// file is its only voice. OPTIONAL at parse and read leniently for the
    /// same reason `options`/`leaning` are: a partial or wrong-typed object
    /// reads as absent and never costs the round its result.
    pub dissent: Option<MailboxDissent>,
    pub handback: MailboxHandback,
    /// pi-result-mailbox D1: where the worker's full report lives. At parse
    /// time this is exactly what the worker DECLARED (absent when it declared
    /// nothing — a result with no report stays legal, never a parse error);
    /// the reader that owns filesystem access resolves it to a real path, or
    /// clears it and says why in `report_note`.
    pub report_path: Option<String>,
    /// Why an expected report is NOT attached — a stale leftover from an
    /// earlier attempt at the same round, or a declared path that is not
    /// there. Always `None` out of the pure parse: a note is a filesystem
    /// FACT, so only the resolving reader can write one. Never a silent
    /// drop and never a silent attach.
    pub report_note: Option<String>,
    pub question: Option<MailboxQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MailboxQuestion {
    pub text: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MailboxDissent {
    pub claim: String,
    pub alternative: String,
    pub severity: String,
    pub new_evidence: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MailboxHandback {
    pub reaction: Option<String>,
    pub skipped: Vec<String>,
    pub unknowns: Vec<String>,
    pub found: Vec<String>,
    pub stopped: Option<String>,
    pub answered: Vec<&'static str>,
}

const REACTIONS: [&str; 4] = ["confirm", "partial", "challenge", "blocked"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MailboxStatus {
    Done,
    Blocked,
    Question,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MailboxError {
    NoResultFile,
    NotJson { round: u32, detail: String },
    NotAnObject { round: u32 },
    MissingField { round: u32, field: &'static str },
    InvalidStatus { round: u32, value: String },
    InvalidQuestion { round: u32, detail: String },
}

impl std::fmt::Display for MailboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailboxError::NoResultFile => write!(f, "no result-N.json file found in mailbox"),
            MailboxError::NotJson { round, detail } => {
                write!(f, "result-{round}.json is not valid JSON: {detail}")
            }
            MailboxError::NotAnObject { round } => {
                write!(f, "result-{round}.json is not a JSON object")
            }
            MailboxError::MissingField { round, field } => {
                write!(f, "result-{round}.json is missing required field \"{field}\"")
            }
            MailboxError::InvalidStatus { round, value } => {
                write!(
                    f,
                    "result-{round}.json has invalid status \"{value}\" (want \"done\" or \"blocked\")"
                )
            }
            MailboxError::InvalidQuestion { round, detail } => {
                write!(f, "result-{round}.json has invalid question: {detail}")
            }
        }
    }
}

impl std::error::Error for MailboxError {}

/// The highest round with a `result-N.json` entry among `entries`, or
/// `None` if there is none. Matches the filename EXACTLY —
/// `result-3.json.tmp`, `result-3.json.bak`, `job.json`, `log.txt`, or any
/// name a partial or in-flight atomic write could leave behind is ignored,
/// never mistaken for a finished round.
pub(crate) fn latest_result_round(entries: &[String]) -> Option<u32> {
    entries.iter().filter_map(|name| parse_result_filename(name)).max()
}

/// `select_latest_round`'s pure refusal half: the same lookup as
/// `latest_result_round`, but a typed `MailboxError::NoResultFile` in place
/// of `None` — the "missing = typed error, never silent green" case,
/// exercised with no filesystem: the caller supplies `entries` from a real
/// directory listing.
pub(crate) fn select_latest_round(entries: &[String]) -> Result<u32, MailboxError> {
    latest_result_round(entries).ok_or(MailboxError::NoResultFile)
}

fn parse_result_filename(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("result-")?.strip_suffix(".json")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// The `dissent` value off a result object, read leniently: `None` unless
/// the value is an object carrying all three of `claim`, `alternative` and
/// `severity` as strings. Nothing here validates the severity — that is
/// `record_dissent`'s single check (D4).
fn parse_dissent(value: Option<&Value>) -> Option<MailboxDissent> {
    let obj = value?.as_object()?;
    let field = |k: &str| obj.get(k).and_then(Value::as_str).map(str::to_string);
    let claim = field("claim")?;
    if claim.trim().is_empty() {
        return None;
    }
    Some(MailboxDissent {
        claim,
        alternative: field("alternative")?,
        severity: field("severity")?,
        new_evidence: field("new_evidence").filter(|e| !e.trim().is_empty()),
    })
}

fn parse_handback(obj: &serde_json::Map<String, Value>) -> MailboxHandback {
    let text = |k: &str| {
        obj.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
    };
    let mut answered = Vec::new();
    let mut list = |k: &'static str| {
        let items: Vec<&Value> = match obj.get(k) {
            None | Some(Value::Null) => return Vec::new(),
            Some(Value::String(s)) if s.trim().is_empty() => return Vec::new(),
            Some(Value::Array(items)) => items.iter().collect(),
            Some(other) => vec![other],
        };
        answered.push(k);
        items
            .into_iter()
            .map(|item| match item {
                Value::String(s) => s.trim().to_string(),
                other => other.to_string(),
            })
            .filter(|s| !s.is_empty())
            .collect()
    };
    MailboxHandback {
        reaction: text("reaction")
            .map(|r| r.to_ascii_lowercase())
            .filter(|r| REACTIONS.contains(&r.as_str())),
        skipped: list("skipped"),
        unknowns: list("unknowns"),
        found: list("found"),
        stopped: text("stopped"),
        answered,
    }
}

/// Parse and schema-validate one round's result text (already read by the
/// caller) into a `MailboxResult`, or a typed `MailboxError` — invalid
/// JSON, a non-object body, a missing field, or a `status` outside the
/// enum are each their own variant, never collapsed into a generic
/// failure.
pub(crate) fn parse_result_text(round: u32, text: &str) -> Result<MailboxResult, MailboxError> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| MailboxError::NotJson { round, detail: e.to_string() })?;
    let obj = value.as_object().ok_or(MailboxError::NotAnObject { round })?;

    let status_str = obj
        .get("status")
        .and_then(Value::as_str)
        .ok_or(MailboxError::MissingField { round, field: "status" })?;
    let (status, question) = match status_str {
        "done" => (MailboxStatus::Done, None),
        "blocked" => (MailboxStatus::Blocked, None),
        "question" => {
            let q_obj = obj
                .get("question")
                .and_then(Value::as_object)
                .ok_or_else(|| MailboxError::InvalidQuestion {
                    round,
                    detail: "missing or non-object question field".to_string(),
                })?;
            let text = q_obj
                .get("text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| MailboxError::InvalidQuestion {
                    round,
                    detail: "question text must be a non-empty string".to_string(),
                })?
                .to_string();
            let kind = q_obj
                .get("kind")
                .and_then(Value::as_str)
                .ok_or_else(|| MailboxError::InvalidQuestion {
                    round,
                    detail: "question kind must be technical, product, or gate".to_string(),
                })?;
            if kind != "technical" && kind != "product" && kind != "gate" {
                return Err(MailboxError::InvalidQuestion {
                    round,
                    detail: format!("unknown question kind \"{kind}\" (want technical, product, or gate)"),
                });
            }
            (MailboxStatus::Question, Some(MailboxQuestion { text, kind: kind.to_string() }))
        }
        other => return Err(MailboxError::InvalidStatus { round, value: other.to_string() }),
    };

    let summary = obj
        .get("summary")
        .and_then(Value::as_str)
        .ok_or(MailboxError::MissingField { round, field: "summary" })?
        .to_string();

    let files_changed_arr = obj
        .get("files_changed")
        .and_then(Value::as_array)
        .ok_or(MailboxError::MissingField { round, field: "files_changed" })?;
    let files_changed = files_changed_arr
        .iter()
        .map(|v| v.as_str().unwrap_or_default().to_string())
        .collect();

    let proof = match obj.get("proof").and_then(Value::as_str) {
        Some(p) => p.to_string(),
        None if status == MailboxStatus::Question => String::new(),
        None => return Err(MailboxError::MissingField { round, field: "proof" }),
    };

    // StopAndAsk: both fields are OPTIONAL and never checked for membership —
    // absent, wrong-typed, or a leaning matching no option all parse, exactly
    // as a result parsed before this pair existed.
    let options = obj
        .get("options")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect())
        .unwrap_or_default();

    let leaning = obj.get("leaning").and_then(Value::as_str).map(str::to_string);

    // slp-followup-gaps D3: read exactly as leniently as the pair above.
    // Absent, not an object, or missing any one of the three fields all read
    // as NO dissent — never a `Malformed` round. The severity string is
    // passed through unchecked (D4): `record_dissent` owns that closed set.
    let dissent = parse_dissent(obj.get("dissent"));
    let handback = parse_handback(obj);

    // pi-result-mailbox D1: read exactly as leniently as the three above.
    // Absent, empty, or wrong-typed all read as NO declared report — a
    // legacy result that predates the report contract parses byte-for-byte
    // as it always did, and never becomes a `Malformed` round.
    let report_path = obj
        .get("report_path")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let knowledge_used = obj.get("knowledge_used").and_then(Value::as_array).map(|arr| {
        arr.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect()
    });

    let principles_used = obj.get("principles_used").and_then(Value::as_array).map(|arr| {
        arr.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect()
    });

    let sync_ack = obj
        .get("sync_ack")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let knowledge_wrong = obj.get("knowledge_wrong").and_then(Value::as_array).map(|arr| {
        arr.iter().map(|v| v.as_str().unwrap_or_default().to_string()).collect()
    });

    Ok(MailboxResult {
        round,
        status,
        summary,
        files_changed,
        proof,
        knowledge_used,
        principles_used,
        sync_ack,
        knowledge_wrong,
        options,
        leaning,
        dissent,
        handback,
        report_path,
        report_note: None,
        question,
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// Job marks (herding-cockpit-completeness D1, D4, D5, D8)
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    Interrupted,
    Cancelled,
    CancelPending,
}

impl Mark {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            Mark::Interrupted => "interrupted",
            Mark::Cancelled => "cancelled",
            Mark::CancelPending => "cancel_pending",
        }
    }

    pub(crate) fn parse(s: &str) -> Option<Self> {
        match s {
            "interrupted" => Some(Mark::Interrupted),
            "cancelled" => Some(Mark::Cancelled),
            "cancel_pending" => Some(Mark::CancelPending),
            _ => None,
        }
    }
}

/// Read the mark on a job, if one holds.
///
/// Returns `None` when `job.json` is missing or unreadable, when `mark` is
/// absent or unparseable. `mark_reason` is returned alongside `mark` as
/// `Some(reason)` when present as a string, or `None` when absent or unreadable.
pub(crate) fn read_mark(bee_dir: &Path, job_id: &str) -> Option<(Mark, Option<String>)> {
    let path = job_path(bee_dir, job_id);
    let value = match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(v) => v,
        _ => return None,
    };
    let obj = value.as_object()?;
    let mark_str = obj.get("mark")?.as_str()?;
    let mark = Mark::parse(mark_str)?;
    let mark_reason = obj
        .get("mark_reason")
        .and_then(Value::as_str)
        .map(str::to_string);
    Some((mark, mark_reason))
}

/// Write a mark to `job.json` for `job_id`, preserving all other keys.
///
/// Sets `mark`, `mark_reason`, and `mark_at` (ms epoch).
pub(crate) fn write_mark(
    bee_dir: &Path,
    job_id: &str,
    mark: Mark,
    reason: &str,
) -> Result<(), String> {
    let path = job_path(bee_dir, job_id);
    let mut obj = match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
        crate::fsutil::ReadJson::Missing => serde_json::Map::new(),
        crate::fsutil::ReadJson::Corrupt => {
            return Err(format!("corrupt JSON in {}", path.display()))
        }
        crate::fsutil::ReadJson::Parsed(_) => {
            return Err(format!("expected JSON object in {}", path.display()))
        }
    };

    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    obj.insert("mark".to_string(), Value::String(mark.as_str().to_string()));
    obj.insert("mark_reason".to_string(), Value::String(reason.to_string()));
    obj.insert(
        "mark_at".to_string(),
        Value::Number(serde_json::Number::from(now_ms)),
    );

    crate::fsutil::write_json_atomic(&path, &Value::Object(obj))
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// Clear the mark from `job.json` for `job_id`, preserving all other keys.
///
/// Removes `mark`, `mark_reason`, and `mark_at`.
pub(crate) fn clear_mark(bee_dir: &Path, job_id: &str) -> Result<(), String> {
    let path = job_path(bee_dir, job_id);
    let mut obj = match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
        crate::fsutil::ReadJson::Missing => return Ok(()),
        crate::fsutil::ReadJson::Corrupt => {
            return Err(format!("corrupt JSON in {}", path.display()))
        }
        crate::fsutil::ReadJson::Parsed(_) => {
            return Err(format!("expected JSON object in {}", path.display()))
        }
    };

    obj.remove("mark");
    obj.remove("mark_reason");
    obj.remove("mark_at");

    crate::fsutil::write_json_atomic(&path, &Value::Object(obj))
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub(crate) fn mark_orphans_with_paseo(
    bee_dir: &Path,
    live_panes: &HashSet<String>,
    paseo: Option<&dyn crate::herding::paseo::PaseoCli>,
) -> Vec<String> {
    let mailbox_base = bee_dir.join("mailbox");
    let rd = match std::fs::read_dir(&mailbox_base) {
        Ok(rd) => rd,
        Err(_) => return Vec::new(),
    };

    let mut job_dirs: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    job_dirs.sort();

    let labelled_agents_res = paseo.map(|p| {
        p.call(&crate::herding::paseo::ls_all_argv())
            .ok()
            .and_then(|out| crate::herding::paseo::parse_ls_agents_checked(&out))
    });
    let ls_agents_opt = labelled_agents_res.flatten();
    let labelled_ids: Option<HashSet<String>> = ls_agents_opt
        .map(|agents| agents.into_iter().filter(|(_, _, archived)| !archived).map(|(id, _, _)| id).collect());

    let mut marked = Vec::new();
    for job_dir in job_dirs {
        let job_id = match job_dir.file_name().and_then(|n| n.to_str()) {
            Some(id) => id.to_string(),
            None => continue,
        };

        let jp = job_path(bee_dir, &job_id);
        let obj = match crate::fsutil::read_json(&jp) {
            crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
            _ => continue,
        };

        let is_paseo = obj.get("transport").and_then(Value::as_str) == Some("paseo");
        if is_paseo {
            if let Some(cli) = paseo {
                let agent_id = match obj.get("paseo_agent_id").and_then(Value::as_str) {
                    Some(a) if !a.trim().is_empty() => a.trim(),
                    _ => continue,
                };

                let has_result = match std::fs::read_dir(&job_dir) {
                    Ok(entries) => entries
                        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                        .any(|name| parse_result_filename(&name).is_some()),
                    Err(_) => false,
                };
                if has_result {
                    continue;
                }

                if read_mark(bee_dir, &job_id).is_some() {
                    continue;
                }

                let is_missing = match labelled_ids {
                    Some(ref set) => !set.contains(agent_id),
                    None => false,
                };

                let is_dead = if is_missing {
                    false
                } else {
                    match cli.call(&crate::herding::paseo::inspect_argv(agent_id)) {
                        Ok(ref out) => crate::herding::paseo::parse_inspect(out) == Some(crate::herding::paseo::PaseoState::Dead),
                        Err(_) => false,
                    }
                };

                if (is_missing || is_dead)
                    && write_mark(bee_dir, &job_id, Mark::Interrupted, "process_restarted").is_ok() {
                        marked.push(job_id);
                    }
            }
            continue;
        }

        let pane_id = match obj.get("pane_id").and_then(Value::as_str) {
            Some(p) if !p.trim().is_empty() => p.trim(),
            _ => continue,
        };

        if live_panes.contains(pane_id) {
            continue;
        }

        let has_result = match std::fs::read_dir(&job_dir) {
            Ok(entries) => entries
                .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                .any(|name| parse_result_filename(&name).is_some()),
            Err(_) => false,
        };
        if has_result {
            continue;
        }

        if read_mark(bee_dir, &job_id).is_some() {
            continue;
        }

        if write_mark(bee_dir, &job_id, Mark::Interrupted, "process_restarted").is_ok() {
            marked.push(job_id);
        }
    }

    marked
}

pub(crate) fn record_worker_status(bee_dir: &Path, job_id: &str, result: &MailboxResult) {
    let status = match result.status {
        MailboxStatus::Done => return,
        MailboxStatus::Blocked => "blocked",
        MailboxStatus::Question => "question",
    };
    let Some(root) = bee_dir.parent() else { return };
    let spec = match crate::fsutil::read_json(&job_path(bee_dir, job_id)) {
        crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    let from_job = |key: &str| spec.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string);
    let cell_id = from_job("cell_id");
    let cell = cell_id
        .as_deref()
        .and_then(|id| crate::verbs::cells::read_cell(root, id).ok().flatten());
    let from_cell = |key: &str| {
        cell.as_ref().and_then(|c| c.get(key)).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string)
    };
    let feature = from_job("feature").or_else(|| from_cell("feature"));
    let role = from_job("role").or_else(|| from_cell("role"));
    crate::errors::record_worker_status(root, status, job_id, cell_id.as_deref(), feature.as_deref(), role.as_deref());
}

/// Write-on-transition helper for job status projection (D2 468c6cb8, plan Open Question 3).
///
/// Reads `last_status` from `job.json`.
/// When `last_status` differs from `now_word` (or is absent and `now_word` is `"stalled"`),
/// writes `last_status = now_word` to `job.json` and returns
/// `Some((previous_or_empty, now_word))`.
/// When equal (or absent and `now_word` is not `"stalled"`), returns `None` and writes nothing.
pub(crate) fn transition_status(
    bee_dir: &Path,
    job_id: &str,
    now_word: &str,
) -> Option<(String, String)> {
    let path = job_path(bee_dir, job_id);
    let mut obj = match crate::fsutil::read_json(&path) {
        crate::fsutil::ReadJson::Parsed(Value::Object(m)) => m,
        _ => return None,
    };

    let prev = obj.get("last_status").and_then(Value::as_str);
    match prev {
        Some(p) => {
            if p == now_word {
                None
            } else {
                let prev_str = p.to_string();
                obj.insert("last_status".to_string(), Value::String(now_word.to_string()));
                if crate::fsutil::write_json_atomic(&path, &Value::Object(obj)).is_ok() {
                    Some((prev_str, now_word.to_string()))
                } else {
                    None
                }
            }
        }
        None => {
            if now_word == "stalled" {
                obj.insert("last_status".to_string(), Value::String(now_word.to_string()));
                if crate::fsutil::write_json_atomic(&path, &Value::Object(obj)).is_ok() {
                    Some((String::new(), now_word.to_string()))
                } else {
                    None
                }
            } else {
                None
            }
        }
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    fn brief(cell_id: Option<&str>, read_only: bool) -> String {
        render_brief(&BriefSpec {
            job_id: "job-1",
            task: "task",
            worktree_root: Path::new("/r/.claude/worktrees/f"),
            files: &[],
            bee_dir: Path::new("/r/.bee"),
            round: 1,
            expertise: &[],
            nickname: "w",
            cell_id,
            allow_question: false,
            read_only,
            time_limits: TimeLimits { ceiling_secs: 60, idle_timeout_secs: 60 },
        })
    }

    #[test]
    fn cell_check_command_is_allowed_in_the_brief_of_a_cell_job() {
        let text = brief(Some("c-1"), false);
        let bee = Path::new("/r/.bee").join("bin").join("bee");
        let allowed = format!(
            "Never run any `bee` command except `bee herding notify`, `bee principle show` and `'{}' test --cell c-1`.",
            bee.display()
        );
        assert!(text.contains(&allowed), "{text}");
        assert!(text.contains("writes one run record; that write is allowed beside the mailbox files."), "{text}");
    }

    #[test]
    fn cell_check_command_is_absent_without_a_cell_or_in_a_read_only_job() {
        let plain = brief(None, false);
        assert!(plain.contains("Never run any `bee` command except `bee herding notify`. Never claim"), "{plain}");
        assert!(plain.contains("is the ONE exception.\nYou may send"), "{plain}");
        assert!(!plain.contains("test --cell"), "{plain}");
        assert!(!brief(Some("c-1"), true).contains("test --cell"));
    }
}
