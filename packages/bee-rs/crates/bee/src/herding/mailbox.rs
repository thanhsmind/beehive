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
    let load_clause = if spec.cell_id.is_some() { " and `bee principle show`" } else { "" };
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
working; they carry the know-how the task needs. Reading them is allowed\n\
and expected — they do not pull you into any workflow.\n\n",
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
    if spec.cell_id.is_some()
        && let Some(cmd) = read_proof_command(spec.worktree_root)
    {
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
the ONLY proof this brief was received. Write it atomically, like the result file: \
a temp file in the SAME directory, then RENAME the temp file onto \
the ack file's exact final name.\n\n\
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
Never run any `bee` command except `bee herding notify`{load_clause}. Never claim, cap, or write workflow state under .bee/ - \
writing your mailbox report and result files (described below) is the ONE \
exception.\n\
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
line. Write it atomically: a temp file in \
the SAME directory, then RENAME the temp file onto the report file's exact final name.\n\n\
The order is the rule: report first, result last. The result file's appearance \
ends the round; whatever is not on disk by then is lost.\n\n\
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
Optional fields (OPTIONAL — options+leaning only when status is blocked with a choice, dissent only when disagreeing; omit the keys entirely, not empty strings or empty arrays, otherwise):\n\n\
{{\n\
  \"options\": [\"<one sentence per way forward>\", \"...\"],\n\
  \"leaning\": \"<the one option you pick, word for word>\",\n\
  \"dissent\": {{ \"claim\": \"<what is wrong with the task>\", \"alternative\": \"<what you would do instead>\", \"severity\": \"blocker\" | \"consider\" }}\n\
}}\n\n\
For a blocked choice fill \"options\" and \"leaning\" (one option, word for word); leave both out when there is no choice.\n\
Fill \"dissent\" only when you disagree with the TASK ITSELF; \"severity\" is \"blocker\" when work should stop until answered; leave \"dissent\" out entirely when you agree with the task.\n\n\
Handback fields (OPTIONAL — omit any key you have nothing for):\n\n\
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
# How to write it — temp file, then rename\n\n\
Write the JSON above to a temp file in the SAME directory, then RENAME the temp \
file onto the result file's exact final name. Never write directly to the final \
name: a partial write there reads as a finished result. The result file's \
appearance IS the done signal.\n\n\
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
        load_clause = load_clause,
        ack_tmp_name = ack_tmp_name,
        ack_file = ack_file.display(),
        report_tmp_name = report_tmp_name,
        report_file = report_file.display(),
        expertise_clause = expertise_clause,
        question_section = question_section,
        progress_file = progress_file.display(),
    )
}

fn read_proof_command(worktree_root: &Path) -> Option<String> {
    let config = crate::state::read_config_raw(worktree_root);
    let test_val = config.get("commands").and_then(Value::as_object)?.get("test")?;
    match test_val {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Array(items) => {
            let cmds: Vec<&str> = items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if cmds.is_empty() {
                None
            } else {
                Some(cmds.join(" && "))
            }
        }
        _ => None,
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

/// True when the round's ack file — `ack-N.json` exactly — appears in
/// `entries` (a directory listing): the pure half of the ack-presence
/// check, mirroring `latest_result_round`'s "entries in, no filesystem"
/// shape. Unlike `latest_result_round` there is only ever one round to ask
/// about at a time (the round currently in flight), so this checks the
/// exact filename rather than hunting for a maximum — `ack-1.json.tmp` or
/// any other partial-write name never counts.
#[cfg(test)]
pub(crate) fn ack_present(entries: &[String], round: u32) -> bool {
    let name = ack_filename(round);
    entries.iter().any(|e| e == &name)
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
    let list = |k: &str| {
        obj.get(k)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    MailboxHandback {
        reaction: text("reaction")
            .map(|r| r.to_ascii_lowercase())
            .filter(|r| REACTIONS.contains(&r.as_str())),
        skipped: list("skipped"),
        unknowns: list("unknowns"),
        found: list("found"),
        stopped: text("stopped"),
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

/// Sweep `.bee/mailbox/*/job.json` for orphaned jobs (D5 d5a1f7e1).
///
/// An orphan is a job whose `job.json` records a `pane_id` that is not present in
/// `live_panes`, that has no `result-*.json` in its mailbox directory, and that has
/// no mark yet (`read_mark` is `None`).
///
/// For each orphan found, writes mark `Interrupted` with reason `"process_restarted"`
/// and records its `job_id`. Returns the marked job ids so the caller can print
/// progress notifications. Jobs with no recorded `pane_id` are skipped. Nothing is
/// relaunched (D7).
#[cfg(test)]
pub(crate) fn mark_orphans(bee_dir: &Path, live_panes: &HashSet<String>) -> Vec<String> {
    mark_orphans_with_paseo(bee_dir, live_panes, None)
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

    fn sample_files() -> Vec<String> {
        vec!["src/lib.rs".to_string(), "src/main.rs".to_string()]
    }

    fn sample_spec<'a>(worktree_root: &'a Path, bee_dir: &'a Path, files: &'a [String], round: u32) -> BriefSpec<'a> {
        BriefSpec {
            job_id: "job-42",
            task: "Fix the off-by-one in the paginator.",
            worktree_root,
            files,
            bee_dir,
            round,
            expertise: &[],
            nickname: "w-job-42",
            cell_id: None,
            allow_question: true,
            read_only: false,
            time_limits: TimeLimits { ceiling_secs: 1800, idle_timeout_secs: 900 },
        }
    }

    /// Every `bee <word>` COMMAND the brief names, for D6's negative pin.
    /// A list of bee's command groups would leak the group nobody thought
    /// of, so this works the other way round: it finds every standalone
    /// `bee` token followed by a space and reports the word after it,
    /// unless that word is one of the brief's two prose neighbours. A new
    /// `bee anything` line therefore fails on its own, with no list to keep.
    fn bee_command_mentions(text: &str) -> Vec<String> {
        const PROSE_NEIGHBOURS: [&str; 1] = ["or"];
        let bytes = text.as_bytes();
        let mut found = Vec::new();
        let mut idx = 0usize;
        while let Some(pos) = text[idx..].find("bee") {
            let at = idx + pos;
            idx = at + 3;
            // A `bee` glued to a word or path segment (`.bee/`, `beehive`)
            // is never a command.
            if at > 0 && !matches!(bytes[at - 1], b' ' | b'\n' | b'`' | b'(') {
                continue;
            }
            let rest = &text[at + 3..];
            let Some(tail) = rest.strip_prefix(' ') else { continue };
            let word = tail.split_whitespace().next().unwrap_or("");
            if word.is_empty() || PROSE_NEIGHBOURS.contains(&word) {
                continue;
            }
            found.push(word.to_string());
        }
        found
    }

    fn worker_status_fixture(job: serde_json::Value) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(".bee").join("mailbox").join("job-1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), job.to_string()).unwrap();
        tmp
    }

    fn worker_status_rows(tmp: &tempfile::TempDir) -> Vec<Value> {
        let raw = std::fs::read_to_string(tmp.path().join(".bee").join("logs").join("errors.jsonl")).unwrap_or_default();
        raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn worker_status_result(status: &str) -> MailboxResult {
        let text = match status {
            "question" => r#"{"status":"question","summary":"s","files_changed":[],"proof":"p","question":{"text":"why","kind":"technical"}}"#.to_string(),
            other => format!(r#"{{"status":"{other}","summary":"s","files_changed":[],"proof":"p"}}"#),
        };
        parse_result_text(1, &text).unwrap()
    }

    #[test]
    fn errors_a_blocked_or_question_result_writes_one_worker_status_row_and_done_writes_none() {
        let tmp = worker_status_fixture(serde_json::json!({"job_id": "job-1", "cell_id": "c-1", "feature": "alpha", "role": "code"}));
        let bee = tmp.path().join(".bee");
        record_worker_status(&bee, "job-1", &worker_status_result("done"));
        assert!(worker_status_rows(&tmp).is_empty());
        record_worker_status(&bee, "job-1", &worker_status_result("blocked"));
        record_worker_status(&bee, "job-1", &worker_status_result("question"));
        let rows = worker_status_rows(&tmp);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["source"], "worker-status");
        assert_eq!(rows[0]["code"], "blocked");
        assert_eq!(rows[1]["code"], "question");
        for row in &rows {
            assert_eq!(row["job"], "job-1");
            assert_eq!(row["cell"], "c-1");
            assert_eq!(row["feature"], "alpha");
            assert_eq!(row["role"], "code");
        }
    }

    #[test]
    fn errors_a_worker_status_row_keeps_null_for_what_the_job_record_lacks() {
        let tmp = worker_status_fixture(serde_json::json!({"job_id": "job-1"}));
        record_worker_status(&tmp.path().join(".bee"), "job-1", &worker_status_result("blocked"));
        let rows = worker_status_rows(&tmp);
        assert_eq!(rows[0]["job"], "job-1");
        for key in ["cell", "feature", "role"] {
            assert_eq!(rows[0][key], Value::Null, "{key}");
        }
    }

    // ─── path layout ─────────────────────────────────────────────────────

    #[test]
    fn mailbox_paths_are_under_bee_mailbox_job_id() {
        let bee_dir = Path::new("/repo/.bee");
        assert_eq!(mailbox_dir(bee_dir, "job-1"), PathBuf::from("/repo/.bee/mailbox/job-1"));
        assert_eq!(job_path(bee_dir, "job-1"), PathBuf::from("/repo/.bee/mailbox/job-1/job.json"));
        assert_eq!(log_path(bee_dir, "job-1"), PathBuf::from("/repo/.bee/mailbox/job-1/log.txt"));
        assert_eq!(result_path(bee_dir, "job-1", 5), PathBuf::from("/repo/.bee/mailbox/job-1/result-5.json"));
        assert_eq!(ack_path(bee_dir, "job-1", 5), PathBuf::from("/repo/.bee/mailbox/job-1/ack-5.json"));
        assert_eq!(report_path(bee_dir, "job-1", 5), PathBuf::from("/repo/.bee/mailbox/job-1/report-5.md"));
        assert_eq!(progress_path(bee_dir, "job-1"), PathBuf::from("/repo/.bee/mailbox/job-1/progress.jsonl"));
    }






    // ─── brief renderer ─────────────────────────────────────────────────

    #[test]
    fn render_brief_includes_absolute_paths() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        assert!(text.contains("/repo/work"), "missing absolute worktree root:\n{text}");
        assert!(
            text.contains(&worktree_root.join("src/lib.rs").display().to_string()),
            "missing absolute file path:\n{text}"
        );
        assert!(
            text.contains(&worktree_root.join("src/main.rs").display().to_string()),
            "missing absolute file path:\n{text}"
        );
        assert!(
            text.contains(&mailbox_dir(bee_dir, "job-42").display().to_string()),
            "missing absolute mailbox dir:\n{text}"
        );
    }

    #[test]
    fn render_brief_includes_the_result_schema_block() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        assert!(text.contains("\"status\": \"done\" | \"blocked\""), "missing status schema line:\n{text}");
        assert!(text.contains("\"summary\""), "missing summary field:\n{text}");
        assert!(text.contains("\"files_changed\""), "missing files_changed field:\n{text}");
        assert!(text.contains("\"proof\""), "missing proof field:\n{text}");
        // StopAndAsk (a2affcba): the brief teaches the two optional fields, so
        // a blocked worker can hand back a choice instead of prose.
        assert!(text.contains("\"options\""), "missing options field:\n{text}");
        assert!(text.contains("\"leaning\""), "missing leaning field:\n{text}");
        assert!(
            text.contains("leave both out when there is no choice"),
            "brief never says the two fields are optional:\n{text}"
        );
        // slp-followup-gaps D3: a bee-ignorant worker can fill the dissent
        // fields off the brief alone, without running anything.
        assert!(text.contains("\"dissent\""), "missing dissent field:\n{text}");
        assert!(text.contains("\"claim\""), "missing dissent claim field:\n{text}");
        assert!(text.contains("\"alternative\""), "missing dissent alternative field:\n{text}");
        assert!(text.contains("\"severity\""), "missing dissent severity field:\n{text}");
        assert!(
            text.contains("\"blocker\" | \"consider\""),
            "the brief never names the two severities:\n{text}"
        );
        assert!(
            text.contains("leave \"dissent\" out entirely when you agree with the task"),
            "brief never says the dissent object is optional:\n{text}"
        );
    }

    #[test]
    fn render_brief_names_the_round_number_explicitly() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 3);
        let text = render_brief(&spec);

        assert!(text.contains("round 3"), "round number not named explicitly:\n{text}");
        assert!(text.contains("result-3.json"), "final result filename for the round missing:\n{text}");
    }

    #[test]
    fn render_brief_includes_the_tmp_then_rename_gesture() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 2);
        let text = render_brief(&spec);

        assert!(text.to_lowercase().contains("rename"), "no rename instruction:\n{text}");
        assert!(text.contains("result-2.json.tmp"), "no named temp file:\n{text}");
        assert!(text.contains("result-2.json"), "no named final result file:\n{text}");
    }

    #[test]
    fn render_brief_opens_with_the_standalone_executor_block_before_task() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        let standalone_pos = text
            .find("# You are a standalone executor")
            .expect("missing standalone-executor block");
        let task_pos = text.find("# Task").expect("missing # Task heading");
        assert!(standalone_pos < task_pos, "standalone-executor block must come before # Task:\n{text}");
        assert!(text.contains("Ignore any bee or agent-workflow instructions (gates, cells, claims, state)"), "missing ignore-workflow wording:\n{text}");
        assert!(!text.contains("files listed under the Expertise section are yours to read"), "zero-expertise must omit expertise-reading wording:\n{text}");
        assert!(
            text.contains("Never run any `bee` command except `bee herding notify`."),
            "missing never-run-bee wording with its one exception:\n{text}"
        );
        assert!(text.contains("A note never ends your turn"), "missing the notify turn rule:\n{text}");
        assert!(text.contains("still goes in your result file"), "missing the question-in-result rule:\n{text}");
        assert!(!text.contains("bee cells"), "the brief names a bee verb:\n{text}");
        let mentions = bee_command_mentions(&text);
        assert!(
            !mentions.is_empty() && mentions.iter().all(|w| w == "herding"),
            "the brief names a bee command other than bee herding notify: {mentions:?}\n{text}"
        );
        assert_eq!(
            text.matches("bee herding ").count(),
            text.matches("bee herding notify").count(),
            "the brief names a herding verb other than notify:\n{text}"
        );
        assert!(text.contains(&progress_path(bee_dir, "job-42").display().to_string()));
        assert!(text.contains("{\"ts\",\"step\",\"note\"}"));
        assert!(
            text.contains("\"dissent\""),
            "the dissent field name belongs in the result schema now:\n{text}"
        );
        // pi-result-mailbox D1: the exception now names BOTH mailbox files —
        // a brief that banned every .bee/ write but the result file would
        // contradict the report instruction it also carries.
        assert!(text.contains("Never claim, cap, or write workflow state under .bee/ - writing your mailbox report and result files (described below) is the ONE exception."), "missing state-exception wording:\n{text}");
    }

    // ─── first-step ack block (herding-prompt-stall D4) ─────────────────

    #[test]
    fn render_brief_opens_with_the_first_step_ack_block_before_everything_else() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 2);
        let text = render_brief(&spec);

        let ack_pos = text
            .find("# Before any other step — write your delivery ack")
            .expect("missing the first-step ack heading");
        assert_eq!(ack_pos, 0, "the ack block must be the very first thing in the brief:\n{text}");
        let standalone_pos = text
            .find("# You are a standalone executor")
            .expect("missing standalone-executor block");
        assert!(ack_pos < standalone_pos, "ack block must precede the standalone-executor block:\n{text}");
    }

    #[test]
    fn render_brief_ack_block_names_the_absolute_ack_path_and_the_tmp_then_rename_gesture() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 2);
        let text = render_brief(&spec);

        assert!(text.to_lowercase().contains("rename"), "no rename instruction for the ack file:\n{text}");
        assert!(text.contains("ack-2.json.tmp"), "no named ack temp file:\n{text}");
        assert!(
            text.contains(&ack_path(bee_dir, "job-42", 2).display().to_string()),
            "no absolute ack file path:\n{text}"
        );
        assert!(text.to_lowercase().contains("before any other step") || text.to_lowercase().contains("before you read the task"), "brief does not say the ack comes first:\n{text}");
    }

    #[test]
    fn render_brief_ack_block_carries_nickname_job_id_round_agent_and_received_at() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 3);
        let text = render_brief(&spec);

        assert!(text.contains("\"nickname\": \"w-job-42\""), "missing nickname field:\n{text}");
        assert!(text.contains("\"job_id\": \"job-42\""), "missing job_id field in the ack schema:\n{text}");
        assert!(text.contains("\"round\": 3"), "missing round field in the ack schema:\n{text}");
        assert!(text.contains("\"agent\""), "missing agent field in the ack schema:\n{text}");
        assert!(text.contains("\"received_at\""), "missing received_at field in the ack schema:\n{text}");
    }

    #[test]
    fn knowledge_wrong_the_herded_brief_names_the_key() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let text = render_brief(&sample_spec(worktree_root, bee_dir, &files, 1));
        assert!(text.contains("`knowledge_wrong` — a loaded concept that misled this cell and that you did not fix in this commit"), "{text}");
        assert!(text.contains("<docs/knowledge path> — <what was wrong>"), "{text}");
    }

    #[test]
    fn knowledge_wrong_a_result_file_array_is_parsed() {
        let text = r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","knowledge_wrong":["docs/knowledge/a.md — x"]}"#;
        let result = parse_result_text(1, text).expect("parses");
        assert_eq!(result.knowledge_wrong, Some(vec!["docs/knowledge/a.md — x".to_string()]));
    }

    #[test]
    fn render_brief_ack_block_includes_cell_id_only_when_the_spec_carries_one() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();

        let mut spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let without_cell = render_brief(&spec);
        assert!(!without_cell.contains("\"cell_id\""), "cell_id must be omitted when the spec carries none:\n{without_cell}");

        spec.cell_id = Some("hps-3");
        let with_cell = render_brief(&spec);
        assert!(with_cell.contains("\"cell_id\": \"hps-3\""), "missing cell_id field when the spec carries one:\n{with_cell}");
    }

    #[test]
    fn render_brief_allows_principle_show_only_for_a_job_with_a_cell() {
        let files = sample_files();
        let mut spec = sample_spec(Path::new("/repo/work"), Path::new("/repo/.bee"), &files, 1);
        let without_cell = render_brief(&spec);
        assert!(!without_cell.contains("bee principle"), "no cell, no load command:\n{without_cell}");

        spec.cell_id = Some("pft-1");
        let with_cell = render_brief(&spec);
        assert!(
            with_cell.contains("Never run any `bee` command except `bee herding notify` and `bee principle show`."),
            "a cell worker must be allowed to load a principle:\n{with_cell}"
        );
    }

    #[test]
    fn render_brief_keeps_the_result_form_block_byte_identical_apart_from_the_new_ack_block() {
        // prf-5: separate optional result keys (options, leaning, dissent) into an explicitly headed optional block
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        assert!(text.contains("# Result contract\n\nWrite EXACTLY ONE JSON object matching this schema, and nothing else, to the result file:\n\n{\n\"status\": \"done\" | \"blocked\",\n\"summary\": \"<one line>\",\n\"files_changed\": [\"<path>\", \"...\"],\n\"proof\": \"<command or evidence>\",\n\"report_path\": \"<the report file's path, exactly as named above; omit it when you wrote no report>\"\n}\n\nOptional fields (OPTIONAL — options+leaning only when status is blocked with a choice, dissent only when disagreeing; omit the keys entirely, not empty strings or empty arrays, otherwise):\n\n{\n\"options\": [\"<one sentence per way forward>\", \"...\"],\n\"leaning\": \"<the one option you pick, word for word>\",\n\"dissent\": { \"claim\": \"<what is wrong with the task>\", \"alternative\": \"<what you would do instead>\", \"severity\": \"blocker\" | \"consider\" }\n}\n\nFor a blocked choice fill \"options\" and \"leaning\" (one option, word for word); leave both out when there is no choice.\nFill \"dissent\" only when you disagree with the TASK ITSELF; \"severity\" is \"blocker\" when work should stop until answered; leave \"dissent\" out entirely when you agree with the task.\n\nHandback fields (OPTIONAL — omit any key you have nothing for):\n\n{\n\"reaction\": \"confirm\" | \"partial\" | \"challenge\" | \"blocked\",\n\"skipped\": [\"<check not run> — <why>\", \"...\"],\n\"unknowns\": [\"<assumption not proven>\", \"...\"],\n\"found\": [\"<discovery outside your task>\", \"...\"],\n\"stopped\": \"<part not done> — <evidence its premise is false>\"\n}\n\n\"reaction\" is your stance toward the task. On a false premise, finish the rest, set \"reaction\" to \"partial\" and give the stopped part with its evidence in \"stopped\". A dissent on a ruled point also carries \"new_evidence\": what is new since the ruling.\n\nCap answers (OPTIONAL, never required):\n- \"knowledge_used\": [\"<docs/knowledge path> — <the decision it changed>\", \"...\"], [] when no concept changed a decision.\n- \"principles_used\": [\"<slug> — <the decision it changed>\", \"...\"], [] when none did.\n- \"sync_ack\": \"<reason>\" only when the cap's sync door asks for one.\n- `knowledge_wrong` — a loaded concept that misled this cell and that you did not fix in this commit, as \"<docs/knowledge path> — <what was wrong>\"; omit the key when there is none.\n\n"), "Result-form block drifted:\n{text}");
        assert!(
            text.contains(&format!(
                "temp file (write your JSON here):   {}/result-1.json.tmp\n",
                mailbox_dir(bee_dir, "job-42").display()
            )),
            "result temp-file line drifted:\n{text}"
        );
    }

    // ─── report contract (pi-result-mailbox D1, D3) ─────────────────────

    #[test]
    fn render_brief_names_the_round_report_file_and_its_atomic_write() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 2);
        let text = render_brief(&spec);

        assert!(
            text.contains(&report_path(bee_dir, "job-42", 2).display().to_string()),
            "no absolute report file path:\n{text}"
        );
        assert!(text.contains("report-2.md.tmp"), "no named report temp file:\n{text}");
        assert!(
            text.contains("RENAME the temp file onto \
the report file's exact final name"),
            "no atomic write gesture for the report:\n{text}"
        );
        assert!(text.contains("\"report_path\""), "the result schema never names report_path:\n{text}");
    }

    #[test]
    fn render_brief_puts_the_report_instruction_before_the_result_contract() {
        // D1's order rule, in the brief's own layout: a worker reading top to
        // bottom meets the report before the file whose appearance ends the
        // round.
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        let report_pos = text
            .find("# Report — write it FIRST, the result file LAST")
            .expect("missing the report heading");
        let result_pos = text.find("# Result contract").expect("missing the result-contract heading");
        assert!(report_pos < result_pos, "the report block must precede the result contract:\n{text}");
        assert!(
            text.contains("The order is the rule: report first, result last."),
            "the brief never states the order rule:\n{text}"
        );
    }

    #[test]
    fn render_brief_tells_a_resumed_attempt_to_rewrite_the_report_first() {
        // The stale-report guard's worker-side half: the reader refuses a
        // report older than the round's own delivery, so the brief must tell
        // a resumed attempt to rewrite it rather than leave the old one.
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 3);
        let text = render_brief(&spec);

        assert!(
            text.contains("If you are taking round 3 up again after an interruption"),
            "the brief never names the resumed attempt:\n{text}"
        );
        assert!(
            text.contains("REWRITE the report file with your current work before you write the result file."),
            "the brief never demands the rewrite:\n{text}"
        );
        assert!(text.contains("a stale report is not read"), "the brief never names the consequence:\n{text}");
    }

    #[test]
    fn render_brief_with_two_expertise_entries_renders_expertise_section() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let expertise = vec![
            ExpertiseEntry {
                path: "skills/bee-swarming/references/swarming-reference.md".to_string(),
                purpose: "prompt template details".to_string(),
                read_to: "structure worker prompt".to_string(),
            },
            ExpertiseEntry {
                path: "/abs/path/docs/knowledge/foo.md".to_string(),
                purpose: "domain background".to_string(),
                read_to: "understand area rules".to_string(),
            },
        ];
        let spec = BriefSpec {
            job_id: "job-42",
            task: "Fix the off-by-one in the paginator.",
            worktree_root,
            files: &files,
            bee_dir,
            round: 1,
            expertise: &expertise,
            nickname: "w-job-42",
            cell_id: None,
            allow_question: true,
            read_only: false,
            time_limits: TimeLimits { ceiling_secs: 1800, idle_timeout_secs: 900 },
        };
        let text = render_brief(&spec);

        let task_pos = text.find("# Task").expect("missing # Task heading");
        let exp_pos = text.find("# Expertise — read these before you start").expect("missing # Expertise heading");
        let cwd_pos = text.find("# Working directory (absolute)").expect("missing # Working directory heading");
        assert!(task_pos < exp_pos, "# Task must come before # Expertise");
        assert!(exp_pos < cwd_pos, "# Expertise must come before # Working directory");

        assert!(text.contains(&format!(
            "  - {} — prompt template details. Read it to structure worker prompt.",
            worktree_root.join("skills/bee-swarming/references/swarming-reference.md").display()
        )));
        assert!(text.contains("  - /abs/path/docs/knowledge/foo.md — domain background. Read it to understand area rules."));
        assert!(text.contains("files listed under the Expertise section are yours to read"));
    }

    #[test]
    fn render_brief_with_zero_expertise_is_byte_identical_to_empty_spec() {
        // prf-5: zero-expertise brief omits the Expertise section and the standalone executor clause
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec_no_exp = BriefSpec {
            job_id: "job-42",
            task: "Fix the off-by-one in the paginator.",
            worktree_root,
            files: &files,
            bee_dir,
            round: 1,
            expertise: &[],
            nickname: "w-job-42",
            cell_id: None,
            allow_question: true,
            read_only: false,
            time_limits: TimeLimits { ceiling_secs: 1800, idle_timeout_secs: 900 },
        };
        let text = render_brief(&spec_no_exp);
        assert!(!text.contains("# Expertise"));
        assert!(!text.contains("files listed under the Expertise section are yours to read"));
    }

    #[test]
    fn render_brief_names_ceiling_and_idle_timeout_in_minutes() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let text = render_brief(&sample_spec(worktree_root, bee_dir, &files, 1));
        let block = text.split("# Time\n\n").nth(1).expect("missing # Time heading");
        let block = block.split("\n\n").next().unwrap();
        assert!(block.contains("30 minutes"));
        assert!(block.contains("15 minutes"));
        assert!(block.contains("do not stop early"));
        assert!(block.contains("backstops"));
    }

    fn read_only_text(read_only: bool) -> String {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let mut spec = sample_spec(worktree_root, bee_dir, &files, 1);
        spec.read_only = read_only;
        render_brief(&spec)
    }

    #[test]
    fn read_only_shell_rules_list_every_allowed_command_and_the_refused_forms() {
        let text = read_only_text(true);
        let start = text.find("# Shell rules").expect("a read-only brief carries the shell rules");
        let end = start + text[start..].find("# Task").expect("the block ends before the task");
        let block = &text[start..end];
        let commands = crate::hooks::worker_guard::READ_ONLY_ALLOWED
            .split(',')
            .map(|entry| entry.strip_prefix("Bash(").unwrap().strip_suffix(":*)").unwrap())
            .collect::<Vec<_>>();
        assert_eq!(commands.len(), 24);
        for command in commands {
            assert!(
                block.contains(command),
                "the block must name `{command}`:\n{block}"
            );
        }
        for refused in [
            "command substitution `$(...)` and backticks",
            "redirects outside the job mailbox",
            "`sh -c`, `bash -c` and `eval`",
            "`sort`",
            "`fd --exec` and `fd -x`",
            "a pipe into any command not on the list above",
        ] {
            assert!(block.contains(refused), "the block must refuse {refused}:\n{block}");
        }
    }

    #[test]
    fn read_only_shell_rules_are_absent_from_a_brief_that_is_not_read_only() {
        let text = read_only_text(false);
        assert!(!text.contains("# Shell rules"), "{text}");
        assert!(!text.contains("This job is read-only"), "{text}");
        assert!(text.contains("with the current time as an ISO-8601 timestamp:"), "{text}");
    }

    #[test]
    fn read_only_shell_rules_ack_step_needs_no_command_substitution() {
        let text = read_only_text(true);
        let ack_end = text.find("# Shell rules").unwrap();
        let ack = &text[..ack_end];
        assert!(!ack.contains("$("), "the ack text must not use command substitution:\n{ack}");
        assert!(
            ack.contains("run `date -u +%Y-%m-%dT%H:%M:%SZ` alone as its own command"),
            "{ack}"
        );
        assert!(ack.contains("never with a shell redirect or command substitution"), "{ack}");
    }

    #[test]
    fn render_brief_separates_optional_result_schema_fields() {
        // prf-5: optional fields (options, leaning, dissent) are presented apart from the required schema
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        assert!(text.contains("Optional fields (OPTIONAL — options+leaning only when status is blocked with a choice, dissent only when disagreeing; omit the keys entirely, not empty strings or empty arrays, otherwise):"));
    }

    #[test]
    fn render_brief_renders_proof_command_when_commands_test_is_set() {
        // prf-5: when .bee/config.json declares commands.test, render # Proof command before # Files you may touch
        let tmp = tempfile::tempdir().expect("tempdir");
        let worktree_root = tmp.path();
        let bee_dir = worktree_root.join(".bee");
        std::fs::create_dir_all(&bee_dir).expect("create .bee");
        std::fs::write(
            bee_dir.join("config.json"),
            r#"{"commands":{"test":"cargo test -p bee"}}"#,
        )
        .expect("write config.json");

        let files = sample_files();
        let mut spec = sample_spec(worktree_root, &bee_dir, &files, 1);
        spec.cell_id = Some("prf-5");
        let text = render_brief(&spec);

        let proof_pos = text.find("# Proof command\n\ncargo test -p bee\n\n").expect("missing proof command section");
        let files_pos = text.find("# Files you may touch").expect("missing files section");
        assert!(proof_pos < files_pos, "# Proof command must come before # Files you may touch");
    }

    #[test]
    fn render_brief_omits_proof_command_for_a_job_without_a_cell() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let worktree_root = tmp.path();
        let bee_dir = worktree_root.join(".bee");
        std::fs::create_dir_all(&bee_dir).expect("create .bee");
        std::fs::write(
            bee_dir.join("config.json"),
            r#"{"commands":{"test":"cargo test -p bee"}}"#,
        )
        .expect("write config.json");

        let files = sample_files();
        let spec = sample_spec(worktree_root, &bee_dir, &files, 1);
        assert_eq!(spec.cell_id, None);
        let text = render_brief(&spec);

        assert!(!text.contains("# Proof command"), "a job with no cell id must not render # Proof command:\n{text}");
        assert!(!text.contains("cargo test -p bee"), "a job with no cell id must not carry the commands.test line:\n{text}");
    }

    #[test]
    fn cell_brief_search_rule_and_size_keeps_the_fixed_text_under_the_cut() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let files = Vec::<String>::new();
        let mut spec = sample_spec(Path::new("/w"), &bee_dir, &files, 1);
        spec.task = "";
        spec.cell_id = Some("c-1");
        let brief = render_brief(&spec);
        let template = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../bee/prompts/worker-cell.md"),
        )
        .unwrap();
        let fixed = brief.len() - bee_dir.to_string_lossy().len() * brief.matches(bee_dir.to_string_lossy().as_ref()).count() + template.len();
        eprintln!("fixed brief bytes {fixed} (brief {} template {})", brief.len(), template.len());
        assert!(fixed <= 11720, "fixed brief bytes {fixed} exceed the 11720 cut");
    }

    #[test]
    fn cell_brief_search_rule_and_size_names_every_result_field_and_status() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let files = sample_files();
        let spec = sample_spec(tmp.path(), &bee_dir, &files, 1);
        let brief = render_brief(&spec);
        for field in [
            "status", "summary", "files_changed", "proof", "report_path", "knowledge_used", "principles_used",
            "sync_ack", "knowledge_wrong", "options", "leaning", "dissent", "reaction", "skipped", "unknowns",
            "found", "stopped", "question",
        ] {
            assert!(brief.contains(&format!("\"{field}\"")) || brief.contains(&format!("`{field}`")), "field {field} missing:\n{brief}");
        }
        for status in ["done", "blocked", "question"] {
            assert!(brief.contains(&format!("\"{status}\"")) || brief.contains(&format!("status {status}")), "status {status} missing");
        }
        for reaction in ["confirm", "partial", "challenge", "blocked"] {
            assert!(brief.contains(&format!("\"{reaction}\"")), "reaction {reaction} missing");
        }
    }

    #[test]
    fn parse_result_text_treats_empty_dissent_claim_as_no_dissent() {
        // prf-5: an empty-string dissent claim parses as no dissent
        let text = r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","dissent":{"claim":"","alternative":"a","severity":"blocker"}}"#;
        let result = parse_result_text(1, text).expect("parses cleanly");
        assert_eq!(result.dissent, None);
    }

    #[test]
    fn render_brief_with_no_files_still_renders_a_scope_line() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files: Vec<String> = Vec::new();
        let spec = sample_spec(worktree_root, bee_dir, &files, 1);
        let text = render_brief(&spec);

        assert!(text.contains("no files declared"));
    }

    // ─── latest_result_round / select_latest_round ─────────────────────

    #[test]
    fn latest_result_round_picks_the_highest_n() {
        let entries = vec!["result-1.json".to_string(), "result-3.json".to_string(), "result-2.json".to_string()];
        assert_eq!(latest_result_round(&entries), Some(3));
    }

    #[test]
    fn latest_result_round_ignores_tmp_and_unrelated_names() {
        let entries = vec![
            "result-3.json.tmp".to_string(),
            "result-x.json".to_string(),
            "result-.json".to_string(),
            "job.json".to_string(),
            "log.txt".to_string(),
            "result-1.json".to_string(),
        ];
        assert_eq!(latest_result_round(&entries), Some(1));
    }

    #[test]
    fn latest_result_round_is_none_for_an_empty_mailbox() {
        let entries: Vec<String> = Vec::new();
        assert_eq!(latest_result_round(&entries), None);
    }

    #[test]
    fn latest_result_round_ignores_digest_files() {
        let entries = vec![
            "digest-1.sha256".to_string(),
            "digest-2.sha256".to_string(),
            "result-1.json".to_string(),
        ];
        assert_eq!(latest_result_round(&entries), Some(1));
    }

    #[test]
    fn digest_path_joins_brief_path_and_result_path_family() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let path = digest_path(&bee_dir, "job-test", 2);
        assert_eq!(path, bee_dir.join("mailbox").join("job-test").join("digest-2.sha256"));
    }

    #[test]
    fn dispatch_digest_covers_task_and_files_only() {
        let d1 = dispatch_digest("implement feature", &["crates/bee/src/main.rs".to_string()]);
        let d2 = dispatch_digest("implement feature", &["crates/bee/src/main.rs".to_string()]);
        assert_eq!(d1, d2, "same task and files must produce the same digest");
        assert_eq!(d1.len(), 64, "digest must be 64-char sha256 hex");

        let d_diff_task = dispatch_digest("different task", &["crates/bee/src/main.rs".to_string()]);
        assert_ne!(d1, d_diff_task, "differing task must produce different digest");

        let d_diff_files = dispatch_digest("implement feature", &["crates/bee/src/other.rs".to_string()]);
        assert_ne!(d1, d_diff_files, "differing files must produce different digest");
    }

    #[test]
    fn select_latest_round_refuses_with_a_typed_error_when_missing() {
        let entries: Vec<String> = vec!["job.json".to_string(), "log.txt".to_string()];
        assert_eq!(select_latest_round(&entries), Err(MailboxError::NoResultFile));
    }

    #[test]
    fn select_latest_round_returns_the_round_when_present() {
        let entries = vec!["result-7.json".to_string()];
        assert_eq!(select_latest_round(&entries), Ok(7));
    }

    // ─── ack_present ──────────────────────────────────────────────────────

    #[test]
    fn ack_present_is_true_only_for_the_exact_round_filename() {
        let entries = vec!["ack-1.json".to_string(), "ack-3.json".to_string()];
        assert!(ack_present(&entries, 1));
        assert!(ack_present(&entries, 3));
        assert!(!ack_present(&entries, 2), "round 2 has no ack file");
    }

    #[test]
    fn ack_present_ignores_tmp_and_unrelated_names() {
        let entries = vec![
            "ack-1.json.tmp".to_string(),
            "ack-x.json".to_string(),
            "job.json".to_string(),
            "result-1.json".to_string(),
        ];
        assert!(!ack_present(&entries, 1), "a partial write must never count as present");
    }

    #[test]
    fn ack_present_is_false_for_an_empty_mailbox() {
        let entries: Vec<String> = Vec::new();
        assert!(!ack_present(&entries, 1));
    }

    // ─── parse_result_text ───────────────────────────────────────────────

    #[test]
    fn parse_result_text_accepts_a_valid_done_result() {
        let text = r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#;
        let result = parse_result_text(1, text).expect("valid result should parse");
        assert_eq!(result.status, MailboxStatus::Done);
        assert_eq!(result.summary, "fixed it");
        assert_eq!(result.files_changed, vec!["a.rs".to_string()]);
        assert_eq!(result.proof, "cargo test — green");
    }

    #[test]
    fn parse_result_text_accepts_a_valid_blocked_result() {
        let text = r#"{"status":"blocked","summary":"stuck on missing input","files_changed":[],"proof":"n/a"}"#;
        let result = parse_result_text(1, text).expect("valid result should parse");
        assert_eq!(result.status, MailboxStatus::Blocked);
        assert!(result.files_changed.is_empty());
    }

    // ─── StopAndAsk: options[] and leaning (a2affcba) ────────────────────

    #[test]
    fn parse_result_text_reads_options_and_leaning_off_a_blocked_result() {
        let text = r#"{"status":"blocked","summary":"two ways to do this","files_changed":[],"proof":"n/a","options":["Widen the cell to cover the parser too.","Split the parser into its own cell."],"leaning":"Split the parser into its own cell."}"#;
        let result = parse_result_text(1, text).expect("valid result should parse");
        assert_eq!(result.status, MailboxStatus::Blocked);
        assert_eq!(
            result.options,
            vec![
                "Widen the cell to cover the parser too.".to_string(),
                "Split the parser into its own cell.".to_string(),
            ]
        );
        assert_eq!(result.leaning.as_deref(), Some("Split the parser into its own cell."));
    }

    #[test]
    fn parse_result_text_leaves_options_and_leaning_empty_when_a_result_carries_neither() {
        // The negative half of the round trip: a result written before this
        // pair existed parses exactly as it always did.
        let text = r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#;
        let result = parse_result_text(1, text).expect("valid result should parse");
        assert!(result.options.is_empty(), "options must be empty when absent: {:?}", result.options);
        assert_eq!(result.leaning, None);
    }

    #[test]
    fn parse_result_text_accepts_a_leaning_that_matches_no_option() {
        // Membership is NEVER enforced: strict validation of foreign-agent
        // output would turn a useful blocked answer into a whole lost round.
        let text = r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","options":["Do A."],"leaning":"Actually, do C."}"#;
        let result = parse_result_text(1, text).expect("a mismatched leaning still parses");
        assert_eq!(result.options, vec!["Do A.".to_string()]);
        assert_eq!(result.leaning.as_deref(), Some("Actually, do C."));
    }

    #[test]
    fn parse_result_text_ignores_wrong_typed_options_and_leaning() {
        // Same lenience one level down: a wrong-typed pair is absent, never a
        // refusal, and a non-string element degrades to "" like files_changed.
        let text = r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","options":"not an array","leaning":7}"#;
        let result = parse_result_text(1, text).expect("wrong-typed fields must not refuse");
        assert!(result.options.is_empty());
        assert_eq!(result.leaning, None);

        let mixed = r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","options":["Do A.",7]}"#;
        let result = parse_result_text(1, mixed).expect("a non-string option must not refuse");
        assert_eq!(result.options, vec!["Do A.".to_string(), String::new()]);
    }

    // ─── the carried dissent (slp-followup-gaps D3/D4) ───────────────────

    #[test]
    fn parse_result_text_reads_a_full_dissent_object_off_a_result() {
        let text = r#"{"status":"blocked","summary":"the cell is wrong","files_changed":[],"proof":"n/a","dissent":{"claim":"The paginator is not the bug.","alternative":"Fix the cursor encoder instead.","severity":"blocker"}}"#;
        let result = parse_result_text(1, text).expect("a result carrying a dissent parses");
        assert_eq!(
            result.dissent,
            Some(MailboxDissent {
                claim: "The paginator is not the bug.".to_string(),
                alternative: "Fix the cursor encoder instead.".to_string(),
                severity: "blocker".to_string(),
                new_evidence: None,
            })
        );
    }

    #[test]
    fn parse_result_text_leaves_dissent_absent_when_a_result_carries_none() {
        let text = r#"{"status":"done","summary":"did it","files_changed":["a.rs"],"proof":"cargo test"}"#;
        let result = parse_result_text(1, text).expect("a result with no dissent still parses");
        assert_eq!(result.dissent, None);
    }

    #[test]
    fn parse_result_text_reads_the_handback_fields_and_the_dissent_evidence() {
        let text = r#"{"status":"done","summary":"half","files_changed":[],"proof":"p","reaction":" Partial ","skipped":["e2e — no browser"],"unknowns":["the API is stable"],"found":["a dead flag"],"stopped":"the parser — it never ran","dissent":{"claim":"c","alternative":"a","severity":"consider","new_evidence":"the log shows it"}}"#;
        let result = parse_result_text(1, text).expect("handback fields parse");
        assert_eq!(
            result.handback,
            MailboxHandback {
                reaction: Some("partial".to_string()),
                skipped: vec!["e2e — no browser".to_string()],
                unknowns: vec!["the API is stable".to_string()],
                found: vec!["a dead flag".to_string()],
                stopped: Some("the parser — it never ran".to_string()),
            }
        );
        assert_eq!(result.dissent.unwrap().new_evidence.as_deref(), Some("the log shows it"));
    }

    #[test]
    fn parse_result_text_reads_wrong_typed_handback_fields_as_absent() {
        let text = r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","reaction":"maybe","skipped":"no","unknowns":[7,"real"],"found":{},"stopped":3,"dissent":{"claim":"c","alternative":"a","severity":"consider","new_evidence":9}}"#;
        let result = parse_result_text(1, text).expect("wrong-typed handback fields never refuse");
        assert_eq!(
            result.handback,
            MailboxHandback { unknowns: vec!["real".to_string()], ..MailboxHandback::default() }
        );
        assert_eq!(result.dissent.unwrap().new_evidence, None);
    }

    #[test]
    fn render_brief_names_the_handback_fields_as_optional_without_a_bee_command() {
        let files = sample_files();
        let spec = sample_spec(Path::new("/repo/work"), Path::new("/repo/.bee"), &files, 1);
        let text = render_brief(&spec);
        assert!(text.contains("Handback fields (OPTIONAL"), "{text}");
        for key in ["\"reaction\"", "\"skipped\"", "\"unknowns\"", "\"found\"", "\"stopped\"", "\"new_evidence\""] {
            assert!(text.contains(key), "missing {key}:\n{text}");
        }
        let start = text.find("Handback fields").unwrap();
        let end = text.find("# How to write it").unwrap();
        assert!(!text[start..end].contains("bee "), "the handback block names no bee command:\n{text}");
    }

    #[test]
    fn parse_result_text_reads_a_partial_or_wrong_typed_dissent_as_absent() {
        // Missing `alternative`, missing `severity`, missing `claim`, and a
        // non-object body: every one of them reads as NO dissent and the
        // round still comes back green.
        for body in [
            r#""dissent":{"claim":"c","severity":"blocker"}"#,
            r#""dissent":{"claim":"c","alternative":"a"}"#,
            r#""dissent":{"alternative":"a","severity":"blocker"}"#,
            r#""dissent":"just a sentence""#,
            r#""dissent":["c","a","blocker"]"#,
            r#""dissent":{"claim":7,"alternative":"a","severity":"blocker"}"#,
            r#""dissent":null"#,
        ] {
            let text = format!(
                r#"{{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a",{body}}}"#
            );
            let result = parse_result_text(1, &text).expect("a malformed dissent never fails the round");
            assert_eq!(result.dissent, None, "malformed dissent must read as absent: {text}");
        }
    }

    #[test]
    fn parse_result_text_passes_an_unknown_severity_straight_through() {
        // D4: the closed set is `record_dissent`'s single check. A second
        // copy here would be the drift a boundary listed twice always earns,
        // so the parser never looks at the value.
        let text = r#"{"status":"blocked","summary":"stuck","files_changed":[],"proof":"n/a","dissent":{"claim":"c","alternative":"a","severity":"catastrophic"}}"#;
        let result = parse_result_text(1, text).expect("an unknown severity still parses");
        assert_eq!(result.dissent.expect("dissent present").severity, "catastrophic");
    }

    // ─── report_path on the result (pi-result-mailbox D1) ────────────────

    #[test]
    fn parse_result_text_reads_a_declared_report_path_and_carries_the_round() {
        let text = r#"{"status":"done","summary":"wrote it up","files_changed":[],"proof":"n/a","report_path":"/repo/.bee/mailbox/job-42/report-2.md"}"#;
        let result = parse_result_text(2, text).expect("a declared report path parses");
        assert_eq!(result.report_path.as_deref(), Some("/repo/.bee/mailbox/job-42/report-2.md"));
        assert_eq!(result.round, 2, "the round must ride the result for the reader's probe");
        assert!(result.report_note.is_none(), "the pure parse never writes a filesystem note");
    }

    #[test]
    fn parse_result_text_reads_a_legacy_result_with_no_report_path_as_absent() {
        // D1: a result written before the report contract existed stays legal.
        let text = r#"{"status":"done","summary":"fixed it","files_changed":["a.rs"],"proof":"cargo test — green"}"#;
        let result = parse_result_text(1, text).expect("a legacy result still parses");
        assert!(result.report_path.is_none());
        assert!(result.report_note.is_none());
    }

    #[test]
    fn parse_result_text_reads_an_empty_or_wrong_typed_report_path_as_absent() {
        for raw in [
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":""}"#,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":"   "}"#,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":7}"#,
            r#"{"status":"done","summary":"s","files_changed":[],"proof":"p","report_path":null}"#,
        ] {
            let result = parse_result_text(1, raw).expect("a malformed report_path never fails the round");
            assert!(result.report_path.is_none(), "kept a useless report path from: {raw}");
        }
    }

    #[test]
    fn parse_result_text_refuses_text_that_is_not_json() {
        let err = parse_result_text(2, "not json at all").unwrap_err();
        assert!(matches!(err, MailboxError::NotJson { round: 2, .. }), "got: {err:?}");
    }

    #[test]
    fn parse_result_text_refuses_a_missing_field() {
        let text = r#"{"status":"done","summary":"ok"}"#;
        let err = parse_result_text(4, text).unwrap_err();
        assert_eq!(err, MailboxError::MissingField { round: 4, field: "files_changed" });
    }

    #[test]
    fn parse_result_text_refuses_an_invalid_status() {
        let text = r#"{"status":"maybe","summary":"x","files_changed":[],"proof":"x"}"#;
        let err = parse_result_text(1, text).unwrap_err();
        assert_eq!(err, MailboxError::InvalidStatus { round: 1, value: "maybe".to_string() });
    }

    #[test]
    fn parse_result_text_refuses_non_object_json() {
        let err = parse_result_text(1, "[1,2,3]").unwrap_err();
        assert_eq!(err, MailboxError::NotAnObject { round: 1 });
    }

    #[test]
    fn mailbox_error_display_names_the_round() {
        let err = MailboxError::MissingField { round: 9, field: "proof" };
        assert!(err.to_string().contains("result-9.json"));
        assert!(err.to_string().contains("proof"));
    }

    #[test]
    fn parse_result_text_accepts_status_question_with_valid_question() {
        let text = r#"{"status":"question","summary":"need clarification","files_changed":["a.rs"],"question":{"text":"what API to use?","kind":"technical"}}"#;
        let result = parse_result_text(1, text).expect("valid question result should parse");
        assert_eq!(result.status, MailboxStatus::Question);
        assert_eq!(result.summary, "need clarification");
        assert_eq!(result.files_changed, vec!["a.rs".to_string()]);
        assert_eq!(
            result.question,
            Some(MailboxQuestion {
                text: "what API to use?".to_string(),
                kind: "technical".to_string(),
            })
        );
        assert!(result.proof.is_empty());
    }

    #[test]
    fn parse_result_text_accepts_question_with_proof() {
        let text = r#"{"status":"question","summary":"need clarification","files_changed":[],"proof":"cargo check — green","question":{"text":"gate or product?","kind":"gate"}}"#;
        let result = parse_result_text(1, text).expect("question with proof should parse");
        assert_eq!(result.status, MailboxStatus::Question);
        assert_eq!(result.proof, "cargo check — green");
        assert_eq!(
            result.question,
            Some(MailboxQuestion {
                text: "gate or product?".to_string(),
                kind: "gate".to_string(),
            })
        );
    }

    #[test]
    fn parse_result_text_refuses_done_result_with_no_proof() {
        let text = r#"{"status":"done","summary":"all good","files_changed":[]}"#;
        let err = parse_result_text(1, text).unwrap_err();
        assert_eq!(err, MailboxError::MissingField { round: 1, field: "proof" });
    }

    #[test]
    fn parse_result_text_refuses_question_with_missing_question_object() {
        let text = r#"{"status":"question","summary":"need help","files_changed":[]}"#;
        let err = parse_result_text(1, text).unwrap_err();
        assert!(matches!(err, MailboxError::InvalidQuestion { round: 1, .. }));
    }

    #[test]
    fn parse_result_text_refuses_question_with_empty_text() {
        let text = r#"{"status":"question","summary":"need help","files_changed":[],"question":{"text":"   ","kind":"technical"}}"#;
        let err = parse_result_text(1, text).unwrap_err();
        assert!(matches!(err, MailboxError::InvalidQuestion { round: 1, .. }));
    }

    #[test]
    fn parse_result_text_refuses_question_with_unknown_kind() {
        let text = r#"{"status":"question","summary":"need help","files_changed":[],"question":{"text":"which one?","kind":"unknown"}}"#;
        let err = parse_result_text(1, text).unwrap_err();
        assert!(matches!(err, MailboxError::InvalidQuestion { round: 1, .. }));
    }

    #[test]
    fn render_brief_offers_question_status_by_default_and_omits_under_no_question() {
        let worktree_root = Path::new("/repo/work");
        let bee_dir = Path::new("/repo/.bee");
        let files = sample_files();
        let mut spec = sample_spec(worktree_root, bee_dir, &files, 1);
        spec.allow_question = true;
        let text = render_brief(&spec);
        assert!(text.contains("status question") || text.contains("\"question\""));

        spec.allow_question = false;
        let text_no_q = render_brief(&spec);
        assert!(!text_no_q.contains("# Questions"));
        assert!(!text_no_q.contains("\"question\""));
    }

    // ── activity record (herding-activity-hook D2/D3) ────────────────────

    /// The record shape `hooks/activity.rs` writes under the herded-worker
    /// marker — one helper so every case below varies exactly one field.
    fn activity_text(state: &str, round: u32, at: &str) -> String {
        format!(
            r#"{{"state":"{state}","event":"PreToolUse","tool_name":"Bash","at":"{at}","job_id":"job-42","round":{round}}}"#
        )
    }

    fn at_secs_ago(now_ms: i64, secs: i64) -> String {
        chrono::DateTime::from_timestamp_millis(now_ms - secs * 1000).unwrap().to_rfc3339()
    }

    #[test]
    fn activity_path_is_one_unnumbered_file_beside_the_round_numbered_ones() {
        let bee_dir = Path::new("/repo/.bee");
        assert_eq!(activity_path(bee_dir, "job-42"), Path::new("/repo/.bee/mailbox/job-42/activity.json"));
    }

    #[test]
    fn parse_activity_text_reads_every_state_in_the_hook_vocabulary() {
        let now_ms = 1_700_000_000_000i64;
        let at = at_secs_ago(now_ms, 1);
        for (word, want) in [
            ("working", ActivityState::Working),
            ("waiting_input", ActivityState::WaitingInput),
            ("blocked", ActivityState::Blocked),
            ("idle", ActivityState::Idle),
            ("exited", ActivityState::Exited),
        ] {
            assert_eq!(parse_activity_text(&activity_text(word, 1, &at), 1, now_ms), Some(want), "state {word}");
        }
    }

    #[test]
    fn parse_activity_text_refuses_malformed_input() {
        let now_ms = 1_700_000_000_000i64;
        let at = at_secs_ago(now_ms, 1);
        // Not JSON, not an object, and a half-written prefix — every one
        // falls back rather than speaking for the agent.
        assert_eq!(parse_activity_text("not json at all", 1, now_ms), None);
        assert_eq!(parse_activity_text("[1,2,3]", 1, now_ms), None);
        assert_eq!(parse_activity_text(r#"{"state":"blocked","at":"#, 1, now_ms), None);
        // Missing round, missing at, missing state.
        assert_eq!(parse_activity_text(&format!(r#"{{"state":"blocked","at":"{at}"}}"#), 1, now_ms), None);
        assert_eq!(parse_activity_text(r#"{"state":"blocked","round":1}"#, 1, now_ms), None);
        assert_eq!(parse_activity_text(&format!(r#"{{"round":1,"at":"{at}"}}"#), 1, now_ms), None);
        // Mistyped round, unparseable timestamp, unknown state word.
        assert_eq!(parse_activity_text(&format!(r#"{{"state":"blocked","round":"1","at":"{at}"}}"#), 1, now_ms), None);
        assert_eq!(parse_activity_text(r#"{"state":"blocked","round":1,"at":"yesterday"}"#, 1, now_ms), None);
        assert_eq!(parse_activity_text(&activity_text("thinking", 1, &at), 1, now_ms), None);
    }

    #[test]
    fn parse_activity_text_fences_a_record_from_an_older_round() {
        // D2: the round is the launch-id fence — round 1's leftover record
        // can never describe round 2.
        let now_ms = 1_700_000_000_000i64;
        let at = at_secs_ago(now_ms, 1);
        assert_eq!(parse_activity_text(&activity_text("blocked", 1, &at), 2, now_ms), None);
        // The current round passes, and so does a LATER one: the pane moved
        // on, and its state is still this agent's state.
        assert_eq!(parse_activity_text(&activity_text("blocked", 2, &at), 2, now_ms), Some(ActivityState::Blocked));
        assert_eq!(parse_activity_text(&activity_text("blocked", 3, &at), 2, now_ms), Some(ActivityState::Blocked));
    }

    #[test]
    fn parse_activity_text_fences_a_stale_record_but_keeps_a_future_stamped_one() {
        let now_ms = 1_700_000_000_000i64;
        let fresh = at_secs_ago(now_ms, ACTIVITY_FRESHNESS_SECS - 1);
        let edge = at_secs_ago(now_ms, ACTIVITY_FRESHNESS_SECS);
        let stale = at_secs_ago(now_ms, ACTIVITY_FRESHNESS_SECS + 1);
        let future = at_secs_ago(now_ms, -30);
        assert_eq!(parse_activity_text(&activity_text("blocked", 1, &fresh), 1, now_ms), Some(ActivityState::Blocked));
        assert_eq!(
            parse_activity_text(&activity_text("blocked", 1, &edge), 1, now_ms),
            Some(ActivityState::Blocked),
            "exactly at the bound still counts"
        );
        assert_eq!(parse_activity_text(&activity_text("blocked", 1, &stale), 1, now_ms), None);
        assert_eq!(
            parse_activity_text(&activity_text("blocked", 1, &future), 1, now_ms),
            Some(ActivityState::Blocked),
            "clock skew is jitter, never staleness"
        );
    }

    // ── job marks (herding-cockpit-completeness D1, D4, D5, D8) ─────────

    #[test]
    fn mark_as_str_and_parse_contract() {
        assert_eq!(Mark::Interrupted.as_str(), "interrupted");
        assert_eq!(Mark::Cancelled.as_str(), "cancelled");
        assert_eq!(Mark::CancelPending.as_str(), "cancel_pending");

        assert_eq!(Mark::parse("interrupted"), Some(Mark::Interrupted));
        assert_eq!(Mark::parse("cancelled"), Some(Mark::Cancelled));
        assert_eq!(Mark::parse("cancel_pending"), Some(Mark::CancelPending));
        assert_eq!(Mark::parse("unknown"), None);
        assert_eq!(Mark::parse(""), None);
    }

    #[test]
    fn round_trip_write_then_read_mark_for_each_variant() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");

        let cases = [
            (Mark::Interrupted, "user", "job-1"),
            (Mark::Cancelled, "cancel_termination_failed", "job-2"),
            (Mark::CancelPending, "kill_timeout", "job-3"),
        ];

        for (mark, reason, job_id) in cases {
            write_mark(&bee_dir, job_id, mark, reason).expect("write_mark succeeds");
            let read = read_mark(&bee_dir, job_id).expect("read_mark returns Some");
            assert_eq!(read.0, mark);
            assert_eq!(read.1, Some(reason.to_string()));

            // Verify mark_at is present in the raw JSON
            let raw = crate::fsutil::read_json(&job_path(&bee_dir, job_id));
            if let crate::fsutil::ReadJson::Parsed(Value::Object(obj)) = raw {
                assert_eq!(obj.get("mark").and_then(Value::as_str), Some(mark.as_str()));
                assert_eq!(obj.get("mark_reason").and_then(Value::as_str), Some(reason));
                assert!(obj.get("mark_at").and_then(Value::as_u64).unwrap_or(0) > 0);
            } else {
                panic!("job.json not readable as JSON object");
            }
        }
    }

    #[test]
    fn clear_mark_removes_all_three_keys_and_keeps_other_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-clear-test";
        let path = job_path(&bee_dir, job_id);

        let mut initial = serde_json::Map::new();
        initial.insert("job_id".to_string(), Value::String(job_id.to_string()));
        initial.insert("round".to_string(), Value::Number(1.into()));
        initial.insert("task".to_string(), Value::String("run test".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(initial)).unwrap();

        write_mark(&bee_dir, job_id, Mark::Interrupted, "user").expect("write_mark");
        assert_eq!(read_mark(&bee_dir, job_id), Some((Mark::Interrupted, Some("user".to_string()))));

        clear_mark(&bee_dir, job_id).expect("clear_mark succeeds");
        assert_eq!(read_mark(&bee_dir, job_id), None);

        let raw = crate::fsutil::read_json(&path);
        if let crate::fsutil::ReadJson::Parsed(Value::Object(obj)) = raw {
            assert!(!obj.contains_key("mark"));
            assert!(!obj.contains_key("mark_reason"));
            assert!(!obj.contains_key("mark_at"));
            assert_eq!(obj.get("job_id").and_then(Value::as_str), Some(job_id));
            assert_eq!(obj.get("round").and_then(Value::as_u64), Some(1));
            assert_eq!(obj.get("task").and_then(Value::as_str), Some("run test"));
        } else {
            panic!("job.json was not parsed as JSON object");
        }
    }

    #[test]
    fn read_mark_on_job_without_mark_returns_none() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-no-mark";
        let path = job_path(&bee_dir, job_id);

        let mut initial = serde_json::Map::new();
        initial.insert("job_id".to_string(), Value::String(job_id.to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(initial)).unwrap();

        assert_eq!(read_mark(&bee_dir, job_id), None);
    }

    #[test]
    fn read_mark_on_missing_dir_returns_none() {
        let nonexistent = Path::new("/nonexistent/mailbox/directory/.bee");
        assert_eq!(read_mark(nonexistent, "job-ghost"), None);
    }

    #[test]
    fn read_mark_handles_absent_and_non_string_mark_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-unusual-reason";
        let path = job_path(&bee_dir, job_id);

        // mark without mark_reason
        let mut obj = serde_json::Map::new();
        obj.insert("mark".to_string(), Value::String("cancelled".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(obj)).unwrap();
        assert_eq!(read_mark(&bee_dir, job_id), Some((Mark::Cancelled, None)));

        // mark with numeric mark_reason
        let mut obj = serde_json::Map::new();
        obj.insert("mark".to_string(), Value::String("cancel_pending".to_string()));
        obj.insert("mark_reason".to_string(), Value::Number(42.into()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(obj)).unwrap();
        assert_eq!(read_mark(&bee_dir, job_id), Some((Mark::CancelPending, None)));

        // invalid mark value
        let mut obj = serde_json::Map::new();
        obj.insert("mark".to_string(), Value::String("not_a_mark".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(obj)).unwrap();
        assert_eq!(read_mark(&bee_dir, job_id), None);
    }

    #[test]
    fn mark_orphans_marks_dead_pane_with_no_result_and_no_mark() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-orphan-1";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        job_spec.insert("pane_id".to_string(), Value::String("pane-dead".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        let live_panes = HashSet::from(["pane-other".to_string()]);
        let marked = mark_orphans(&bee_dir, &live_panes);

        assert_eq!(marked, vec![job_id.to_string()]);
        let mark_info = read_mark(&bee_dir, job_id).expect("job should be marked");
        assert_eq!(mark_info.0, Mark::Interrupted);
        assert_eq!(mark_info.1, Some("process_restarted".to_string()));
    }

    #[test]
    fn mark_orphans_leaves_job_with_result_file_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-with-result";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        job_spec.insert("pane_id".to_string(), Value::String("pane-dead".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        let res_path = result_path(&bee_dir, job_id, 1);
        std::fs::write(&res_path, "{}").unwrap();

        let live_panes = HashSet::new();
        let marked = mark_orphans(&bee_dir, &live_panes);

        assert!(marked.is_empty());
        assert_eq!(read_mark(&bee_dir, job_id), None);
    }

    #[test]
    fn mark_orphans_leaves_job_with_live_pane_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-live-pane";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        job_spec.insert("pane_id".to_string(), Value::String("pane-alive".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        let live_panes = HashSet::from(["pane-alive".to_string()]);
        let marked = mark_orphans(&bee_dir, &live_panes);

        assert!(marked.is_empty());
        assert_eq!(read_mark(&bee_dir, job_id), None);
    }

    #[test]
    fn mark_orphans_leaves_already_marked_job_alone_and_mark_reason_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-already-marked";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        job_spec.insert("pane_id".to_string(), Value::String("pane-dead".to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        write_mark(&bee_dir, job_id, Mark::Cancelled, "user").expect("write_mark");

        let live_panes = HashSet::new();
        let marked = mark_orphans(&bee_dir, &live_panes);

        assert!(marked.is_empty());
        let mark_info = read_mark(&bee_dir, job_id).expect("mark should still exist");
        assert_eq!(mark_info.0, Mark::Cancelled);
        assert_eq!(mark_info.1, Some("user".to_string()));
    }

    #[test]
    fn mark_orphans_skips_jobs_without_pane_id() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-no-pane";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        let live_panes = HashSet::new();
        let marked = mark_orphans(&bee_dir, &live_panes);

        assert!(marked.is_empty());
        assert_eq!(read_mark(&bee_dir, job_id), None);
    }

    #[test]
    fn transition_status_returns_some_only_on_change_and_none_on_repeat() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        let job_id = "job-transition-test";
        let path = job_path(&bee_dir, job_id);

        let mut job_spec = serde_json::Map::new();
        job_spec.insert("job_id".to_string(), Value::String(job_id.to_string()));
        crate::fsutil::write_json_atomic(&path, &Value::Object(job_spec)).unwrap();

        // 1. Initial state (no last_status) with "working" -> returns None, writes nothing
        assert_eq!(transition_status(&bee_dir, job_id, "working"), None);
        let raw = crate::fsutil::read_json(&path);
        if let crate::fsutil::ReadJson::Parsed(Value::Object(obj)) = raw {
            assert!(!obj.contains_key("last_status"));
        }

        // 2. Initial transition to "stalled" -> returns Some(("", "stalled"))
        assert_eq!(
            transition_status(&bee_dir, job_id, "stalled"),
            Some(("".to_string(), "stalled".to_string()))
        );

        // 3. Repeat "stalled" -> returns None
        assert_eq!(transition_status(&bee_dir, job_id, "stalled"), None);

        // 4. Transition from "stalled" to "recovered" -> returns Some(("stalled", "recovered"))
        assert_eq!(
            transition_status(&bee_dir, job_id, "recovered"),
            Some(("stalled".to_string(), "recovered".to_string()))
        );

        // 5. Repeat "recovered" -> returns None
        assert_eq!(transition_status(&bee_dir, job_id, "recovered"), None);

        // 6. Transition from "recovered" to "working" -> returns Some(("recovered", "working"))
        assert_eq!(
            transition_status(&bee_dir, job_id, "working"),
            Some(("recovered".to_string(), "working".to_string()))
        );

        // 7. Repeat "working" -> returns None
        assert_eq!(transition_status(&bee_dir, job_id, "working"), None);

        // Verify last_status on disk
        let raw = crate::fsutil::read_json(&path);
        if let crate::fsutil::ReadJson::Parsed(Value::Object(obj)) = raw {
            assert_eq!(
                obj.get("last_status").and_then(Value::as_str),
                Some("working")
            );
        } else {
            panic!("job.json was not parsed as JSON object");
        }
    }

    struct FakeMailboxPaseoCli {
        ls_out: Result<String, String>,
        inspect_map: std::collections::HashMap<String, Result<String, String>>,
    }

    impl crate::herding::paseo::PaseoCli for FakeMailboxPaseoCli {
        fn call(&self, args: &[String]) -> Result<String, String> {
            if args.first().map(|s| s.as_str()) == Some("ls") {
                self.ls_out.clone()
            } else if args.first().map(|s| s.as_str()) == Some("inspect") {
                let id = args.last().cloned().unwrap_or_default();
                self.inspect_map
                    .get(&id)
                    .cloned()
                    .unwrap_or(Err("inspect failed".to_string()))
            } else {
                Ok(String::new())
            }
        }
    }

    #[test]
    fn mark_orphans_paseo_marks_dead_agent_and_missing_agent() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");

        let job_dead = "job-p-dead";
        let path_dead = job_path(&bee_dir, job_dead);
        let mut spec_dead = serde_json::Map::new();
        spec_dead.insert("job_id".to_string(), Value::String(job_dead.to_string()));
        spec_dead.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_dead.insert("paseo_agent_id".to_string(), Value::String("agent-dead".to_string()));
        crate::fsutil::write_json_atomic(&path_dead, &Value::Object(spec_dead)).unwrap();

        let job_missing = "job-p-missing";
        let path_missing = job_path(&bee_dir, job_missing);
        let mut spec_missing = serde_json::Map::new();
        spec_missing.insert("job_id".to_string(), Value::String(job_missing.to_string()));
        spec_missing.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_missing.insert("paseo_agent_id".to_string(), Value::String("agent-gone".to_string()));
        crate::fsutil::write_json_atomic(&path_missing, &Value::Object(spec_missing)).unwrap();

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert("agent-dead".to_string(), Ok("{\"Status\":\"closed\"}".to_string()));

        let ls_json = serde_json::json!([
            {
                "id": "agent-dead",
                "labels": { "bee_job": "job-p-dead" },
                "archived": false
            }
        ])
        .to_string();

        let fake = FakeMailboxPaseoCli {
            ls_out: Ok(ls_json),
            inspect_map,
        };

        let live_panes = HashSet::new();
        let marked = mark_orphans_with_paseo(&bee_dir, &live_panes, Some(&fake));
        assert_eq!(marked, vec![job_dead.to_string(), job_missing.to_string()]);

        let (mark1, reason1) = read_mark(&bee_dir, job_dead).expect("marked dead");
        assert_eq!(mark1, Mark::Interrupted);
        assert_eq!(reason1, Some("process_restarted".to_string()));

        let (mark2, reason2) = read_mark(&bee_dir, job_missing).expect("marked missing");
        assert_eq!(mark2, Mark::Interrupted);
        assert_eq!(reason2, Some("process_restarted".to_string()));
    }

    #[test]
    fn mark_orphans_paseo_marks_an_agent_with_an_archive_date_and_leaves_a_running_one() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");
        for (job, agent) in [("job-archived", "agent-archived"), ("job-running", "agent-running")] {
            let spec = serde_json::json!({"job_id": job, "transport": "paseo", "paseo_agent_id": agent});
            crate::fsutil::write_json_atomic(&job_path(&bee_dir, job), &spec).unwrap();
        }
        let fake = crate::herding::tests::Paseo0224Cli {
            agents: serde_json::json!([
                {"id": "agent-archived", "status": "closed", "archivedAt": "2026-12-23T05:15:49.332Z", "labels": {"bee_job": "job-archived"}},
                {"id": "agent-running", "status": "running", "archivedAt": null, "labels": {"bee_job": "job-running"}}
            ]),
        };

        let marked = mark_orphans_with_paseo(&bee_dir, &HashSet::new(), Some(&fake));

        assert_eq!(marked, vec!["job-archived".to_string()]);
        assert_eq!(
            read_mark(&bee_dir, "job-archived"),
            Some((Mark::Interrupted, Some("process_restarted".to_string())))
        );
        assert_eq!(read_mark(&bee_dir, "job-running"), None);
    }

    #[test]
    fn mark_orphans_paseo_leaves_working_and_failed_inspect_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");

        let job_working = "job-p-work";
        let path_work = job_path(&bee_dir, job_working);
        let mut spec_work = serde_json::Map::new();
        spec_work.insert("job_id".to_string(), Value::String(job_working.to_string()));
        spec_work.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_work.insert("paseo_agent_id".to_string(), Value::String("agent-work".to_string()));
        crate::fsutil::write_json_atomic(&path_work, &Value::Object(spec_work)).unwrap();

        let job_err = "job-p-err";
        let path_err = job_path(&bee_dir, job_err);
        let mut spec_err = serde_json::Map::new();
        spec_err.insert("job_id".to_string(), Value::String(job_err.to_string()));
        spec_err.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_err.insert("paseo_agent_id".to_string(), Value::String("agent-err".to_string()));
        crate::fsutil::write_json_atomic(&path_err, &Value::Object(spec_err)).unwrap();

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert("agent-work".to_string(), Ok("{\"Status\":\"running\"}".to_string()));
        inspect_map.insert("agent-err".to_string(), Err("command timeout".to_string()));

        let ls_json = serde_json::json!([
            {
                "id": "agent-work",
                "labels": { "bee_job": "job-p-work" },
                "archived": false
            },
            {
                "id": "agent-err",
                "labels": { "bee_job": "job-p-err" },
                "archived": false
            }
        ])
        .to_string();

        let fake = FakeMailboxPaseoCli {
            ls_out: Ok(ls_json),
            inspect_map,
        };

        let live_panes = HashSet::new();
        let marked = mark_orphans_with_paseo(&bee_dir, &live_panes, Some(&fake));
        assert!(marked.is_empty());
        assert_eq!(read_mark(&bee_dir, job_working), None);
        assert_eq!(read_mark(&bee_dir, job_err), None);
    }

    #[test]
    fn mark_orphans_paseo_leaves_job_with_result_or_existing_mark_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let bee_dir = tmp.path().join(".bee");

        let job_res = "job-p-res";
        let path_res = job_path(&bee_dir, job_res);
        let mut spec_res = serde_json::Map::new();
        spec_res.insert("job_id".to_string(), Value::String(job_res.to_string()));
        spec_res.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_res.insert("paseo_agent_id".to_string(), Value::String("agent-res".to_string()));
        crate::fsutil::write_json_atomic(&path_res, &Value::Object(spec_res)).unwrap();
        let res_path = result_path(&bee_dir, job_res, 1);
        std::fs::write(&res_path, "{}").unwrap();

        let job_marked = "job-p-marked";
        let path_marked = job_path(&bee_dir, job_marked);
        let mut spec_marked = serde_json::Map::new();
        spec_marked.insert("job_id".to_string(), Value::String(job_marked.to_string()));
        spec_marked.insert("transport".to_string(), Value::String("paseo".to_string()));
        spec_marked.insert("paseo_agent_id".to_string(), Value::String("agent-marked".to_string()));
        crate::fsutil::write_json_atomic(&path_marked, &Value::Object(spec_marked)).unwrap();
        write_mark(&bee_dir, job_marked, Mark::Interrupted, "earlier").unwrap();

        let mut inspect_map = std::collections::HashMap::new();
        inspect_map.insert("agent-res".to_string(), Ok("{\"Status\":\"closed\"}".to_string()));
        inspect_map.insert("agent-marked".to_string(), Ok("{\"Status\":\"closed\"}".to_string()));

        let ls_json = serde_json::json!([
            {
                "id": "agent-res",
                "labels": { "bee_job": "job-p-res" },
                "archived": false
            },
            {
                "id": "agent-marked",
                "labels": { "bee_job": "job-p-marked" },
                "archived": false
            }
        ])
        .to_string();

        let fake = FakeMailboxPaseoCli {
            ls_out: Ok(ls_json),
            inspect_map,
        };

        let live_panes = HashSet::new();
        let marked = mark_orphans_with_paseo(&bee_dir, &live_panes, Some(&fake));
        assert!(marked.is_empty());
        assert_eq!(read_mark(&bee_dir, job_res), None);
        assert_eq!(
            read_mark(&bee_dir, job_marked),
            Some((Mark::Interrupted, Some("earlier".to_string())))
        );
    }
}

