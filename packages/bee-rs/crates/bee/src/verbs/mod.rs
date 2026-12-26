// verbs — natively-served porcelain verbs. Each module exposes
// `try_native(args, t0) -> Option<ExitCode>`: Some(code) when it served the
// command end to end, None to fall through to the Node delegate. A probe
// must produce NO output before returning None.
//
// Shared plumbing lives here: the direct-run timing wrapper (timings.jsonl +
// the "[bee] <cmd> Nms" stderr line) and the no-root error path — both
// byte-identical to bee.mjs's own.

use crate::fsutil::append_jsonl;
use crate::jsjson;
use serde_json::json;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

pub mod audit;
pub mod backlog;
pub mod bench_group;
pub mod brief;
pub mod blind;
pub mod capture;
pub mod ci_group;
pub mod deep_verify;
pub mod principle_group;
pub mod verdict;
pub mod verify;
pub mod cells;
pub mod config;
pub mod decisions;
pub mod deferred_queue;
pub mod design_group;
pub mod detector;
pub mod discovery;
pub mod drivers;
pub mod feature_group;
pub mod feedback;
pub mod fix_at;
pub mod handoff_ledger;
pub mod help;
pub mod intent_group;
pub mod knowledge;
pub mod lead_group;
pub mod mailbox;
pub mod mailbox_digest; // library module (no try_native) — never probed below
pub mod models_group;
pub mod nav;
pub mod protocol;
pub mod report;
pub mod policy;
pub mod eval_group;
pub mod eval_l0;
pub mod eval_proposals;
pub mod scores_group;
pub mod report_errors;
pub mod report_outcomes;
pub mod report_cap_proof;
pub mod report_scores;
pub mod report_context;
pub mod report_usage;
pub mod reservations;
pub mod reviews;
pub mod staging;
pub mod state_group;
pub mod storage_group;
pub mod status_brief;
pub mod status_full;
pub mod supervisor;
pub mod team_profiles;
pub(crate) mod test_impact;
pub mod test_runner;
pub mod timings;
pub mod skillstation_group;
pub mod tmp_group;
pub mod upkeep_group;
pub mod plan_group;
pub mod work;
pub mod triggers;
pub mod workflow_store; // library module (no try_native) — never probed below
pub mod workspace_store; // library module (no try_native) — never probed below
pub mod worktree;

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    // help probes FIRST: in bee.mjs, --help short-circuits main() before root
    // resolution, and group-scoped help fires before dispatch — so a `--help`
    // anywhere in the flag section must never reach a verb probe.
    if let Some(code) = help::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = status_brief::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = status_full::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = status_full::recovery_verb::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = cells::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = state_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = drivers::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = test_runner::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = timings::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = reservations::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = worktree::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = feature_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = staging::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = decisions::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = audit::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = backlog::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = capture::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = deferred_queue::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = discovery::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = feedback::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = policy::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = eval_proposals::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = eval_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = scores_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = bench_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = ci_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = deep_verify::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = verdict::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = nav::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = verify::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = lead_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_errors::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_scores::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_cap_proof::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_outcomes::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_context::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = report_usage::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = intent_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = reviews::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = storage_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = tmp_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = skillstation_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = principle_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = upkeep_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = plan_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = design_group::try_native(args, t0) {
        return Some(code);
    }
    // hm-1 registered `mailbox` as a library module with no probe, because the
    // one command the human-mailbox feature owes its consumer (D6's read flip)
    // was still to come. hm-8 shipped it, so the group is probed like any
    // other from here on.
    if let Some(code) = mailbox::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = triggers::try_native(args, t0) {
        return Some(code);
    }
    // slp-blind-lanes D2(d) — the convergence door. `bee blind check` reads a
    // dossier the caller names and refuses a malformed one by the name of the
    // offending section; it owns no store of its own.
    if let Some(code) = blind::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = supervisor::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = detector::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = work::try_native(args, t0) {
        return Some(code);
    }
    // models-show-verb D1: the role table is a READ verb, so an agent never
    // has to parse .bee/config.json by hand to learn what a role means.
    if let Some(code) = models_group::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = team_profiles::try_native(args, t0) {
        return Some(code);
    }
    if let Some(code) = config::try_native(args, t0) {
        return Some(code);
    }
    knowledge::try_native(args, t0)
}

/// bee.mjs's direct-run timing wrapper: fail-open append to
/// .bee/logs/timings.jsonl + the always-printed stderr line.
pub(crate) fn record_timing(root: &Path, cmd: &str, t0: Instant, ok: bool) {
    record_timing_for(root, cmd, t0, ok, crate::session_identity::env_session_id());
}

pub(crate) fn record_timing_for(root: &Path, cmd: &str, t0: Instant, ok: bool, session: Option<String>) {
    let ms = t0.elapsed().as_millis() as u64;
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let cwd = std::env::current_dir().unwrap_or_else(|_| root.to_path_buf());
    let refusal = crate::errors::take_refusal();
    let code = (!ok).then(|| crate::errors::code_from_text(refusal.as_deref().unwrap_or(""), cmd));
    let row = timing_row(root, cmd, ms, ok, &ts, session.as_deref(), code.as_deref(), &cwd);
    let _ = append_jsonl(&root.join(".bee").join("logs").join("timings.jsonl"), &row);
    if !ok {
        let feature = resolve_feature(root, session.as_deref(), &cwd);
        crate::errors::record(root, &crate::errors::cli_refusal(&ts, cmd, refusal.as_deref(), feature, session));
    }
    eprintln!("[bee] {cmd} {ms}ms");
}

pub(crate) fn timing_feature(root: &Path, session_id: Option<&str>) -> Option<String> {
    state_group::store::session_binding(Some(session_id?), root).ok()?.1
}

fn resolve_feature(root: &Path, session_id: Option<&str>, cwd: &Path) -> Option<String> {
    timing_feature(root, session_id).or_else(|| worktree_lane_feature(cwd))
}

fn worktree_lane_feature(cwd: &Path) -> Option<String> {
    match crate::roots::resolve_store_root_worktree(cwd) {
        crate::roots::RootsWt::Go(roots) if roots.linked.as_ref().is_some_and(|l| l.granted()) => {
            status_full::read_worktree_feature(&roots.work_root.to_string_lossy())
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn timing_row(
    root: &Path,
    cmd: &str,
    ms: u64,
    ok: bool,
    ts: &str,
    session_id: Option<&str>,
    code: Option<&str>,
    cwd: &Path,
) -> serde_json::Value {
    let feature = resolve_feature(root, session_id, cwd);
    json!({"ts": ts, "cmd": cmd, "ms": ms, "ok": ok, "code": code, "session": session_id, "feature": feature})
}

/// CUTOVER: the shared emission for every `Roots::Unsupported` arm. There is
/// no runtime behind the binary any more, so a door that cannot serve a root
/// shape must SAY SO — never return None into silence.
///
/// * `LinkInvalid` is not a refusal at all, it is Node's own
///   `WorktreeLinkInvalidError` emission reproduced byte-for-byte (message,
///   stream, exit code, and the timings.jsonl append it skips).
/// * `GrantedWorktree` is a real refusal, and it names the checkout to run
///   from rather than leaving the caller to guess.
pub(crate) fn emit_unsupported_root(
    cwd: &Path,
    cmd: &str,
    use_json: bool,
    t0: Instant,
    why: &crate::roots::Unsupported,
) -> ExitCode {
    match why {
        crate::roots::Unsupported::LinkInvalid(message) => {
            crate::link_invalid::emit_link_invalid(message, cmd, use_json, t0)
        }
        crate::roots::Unsupported::GrantedWorktree { main_root } => {
            let msg = format!(
                "bee {cmd}: refused inside a granted feature worktree — this command reads the shared control plane (sessions, claims, workers, workflows, handoff), which lives in the main checkout. FIX: run it from {}.",
                main_root.display()
            );
            if use_json {
                println!("{}", jsjson::stringify(&json!({ "error": msg })));
            } else {
                eprintln!("{msg}");
            }
            crate::errors::note_refusal(&format!("[granted_worktree_control_plane] {msg}"));
            record_timing(cwd, cmd, t0, false);
            ExitCode::FAILURE
        }
    }
}

/// main()'s no-root emitError path + timing, for any verb.
pub(crate) fn emit_no_root_error(cwd: &Path, cmd: &str, use_json: bool, t0: Instant) -> ExitCode {
    let msg = "No bee repo root found (no .bee/onboarding.json or .git up the tree). Run bee-hive onboarding.";
    if use_json {
        println!("{}", jsjson::stringify(&json!({ "error": msg })));
    } else {
        eprintln!("{msg}");
    }
    crate::errors::note_refusal(&format!("[no_bee_root] {msg}"));
    record_timing(cwd, cmd, t0, false);
    ExitCode::FAILURE
}
