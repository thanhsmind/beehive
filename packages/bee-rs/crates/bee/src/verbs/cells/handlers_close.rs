// verb handlers: cap, finish, block, drop, unclaim, reopen, tier
//
// Split out of the single 9.4k-line verbs/cells.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{read_json, write_json_atomic, ReadJson};
use crate::jsjson;
use crate::lock;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root, resolve_store_root_worktree, Roots, RootsWt};
use crate::state as bstate;
// dol-1: the ONE rendering of a deviation entry, borrowed from the reader
// that mines them (`verbs/knowledge/promote.rs`) rather than copied — two
// copies of those match arms would drift, and the cap's dedup must agree
// with the miner's own idea of what counts as the same deviation.
use crate::verbs::knowledge::deviation_text;
// hm-2 (docs/history/human-mailbox/CONTEXT.md D4): the entry layer a
// clean stop appends to the moment it happens. See the three-stops map
// above `record_cap_in_mailbox`.
use crate::verbs::mailbox;
use crate::verbs::reservations as rsv;
use crate::verbs::reservations::{Err2, FlagV, Out, R2};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Number, Value};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ── cells cap / cells finish ───────────────────────────────────────────────

pub(crate) const CAP_FLAGS: [&str; 22] = [
    "id",
    "outcome",
    "files",
    "deviations-file",
    "deviation",
    "friction",
    "override-judge",
    "session-id",
    "force-ownership",
    "commit-pending",
    "inline-reason",
    "report",
    "report-file",
    "sync-ack",
    "mistake",
    "no-mistakes",
    "fix-at",
    "knowledge-used",
    "no-knowledge-used",
    "principle-used",
    "no-principle-used",
    "knowledge-wrong",
];

pub(crate) const FINISH_FLAGS: [&str; 25] = [
    "id",
    "outcome",
    "files",
    "deviations-file",
    "deviation",
    "friction",
    "override-judge",
    "session-id",
    "force-ownership",
    "commit-pending",
    "inline-reason",
    "report",
    "report-file",
    "sync-ack",
    "mistake",
    "no-mistakes",
    "fix-at",
    "knowledge-used",
    "no-knowledge-used",
    "principle-used",
    "no-principle-used",
    "knowledge-wrong",
    "from-job",
    "proof-result",
    "proof-reason",
];

/// resolveDeclaredBehaviorChange (E6).
pub(crate) fn resolve_declared_behavior_change(cell: &Map<String, Value>) -> bool {
    match cell.get("behavior_change") {
        Some(Value::Bool(true)) => true,
        Some(Value::Bool(false)) => false,
        _ => {
            let trace = cell.get("trace");
            matches!(trace, Some(t) if js_truthy(t))
                && matches!(
                    trace.and_then(|t| t.get("behavior_change")),
                    Some(Value::Bool(true))
                )
        }
    }
}

/// parseDeviationsFile.
pub(crate) fn parse_deviations_file(file: &str) -> MR<Vec<Value>> {
    let raw = read_file_text(file, "deviations")?;
    match parse_json_js(&raw, false) {
        JsParse::Value(Value::Array(a)) => Ok(a),
        JsParse::Value(other) => Ok(vec![Value::String(jsjson::js_to_string(&other))]),
        // Node's `catch`: not JSON -> one deviation per non-blank line. A
        // lone-surrogate escape now takes that same branch.
        JsParse::NotJson => Ok(raw
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .filter(|l| !js_trim(l).is_empty())
            .map(|l| Value::String(l.to_string()))
            .collect()),
    }
}

#[derive(Clone)]
pub(crate) struct CapFlags {
    pub(crate) id: String,
    pub(crate) outcome: Option<String>,       // flags.outcome ? String : undefined
    pub(crate) friction: Option<String>,      // flags.friction ? String : null
    pub(crate) files_changed: Vec<Value>,
    pub(crate) deviations: Vec<Value>,
    /// frd-1: `--deviation "<one line>"`, RAW (untrimmed) — `None` = not
    /// passed. Validated (refused if it trims to empty) and trimmed at cap
    /// time in `cap_cell_from_flags`, then appended to `deviations` above.
    /// dol-1: this flag is for a deviation the ORCHESTRATOR observed and
    /// the worker did NOT report — a worker's own structured deviations
    /// (`--report`'s `deviations` array) are merged into `trace.deviations`
    /// by `cap_cell_from_flags` itself, so nobody re-types a report line
    /// here to get it into the pattern-candidate mining
    /// `verbs/knowledge/promote.rs` reads. The flag parser (`rsv::Flags`,
    /// mirroring `--did` on `capture add`) is single-value — a repeated
    /// `--deviation` keeps only the LAST occurrence — so this carries one
    /// line per cap/finish call, same discipline as every other value flag
    /// here.
    pub(crate) deviation: Option<String>,
    pub(crate) override_reason: String,       // trimmed; '' = none
    pub(crate) session_flag: Option<String>,
    pub(crate) force_ownership: bool,
    /// D6 (hook-teeth CONTEXT.md): `--commit-pending <reason>`, trimmed;
    /// `None` = not passed. Escapes the commit-trailer check below and is
    /// recorded on the capped cell's own `trace.commit_pending`.
    pub(crate) commit_pending: Option<String>,
    /// wp-1 (AGENTS.md "never zero execution workers"): `--inline-reason
    /// <reason>`, trimmed; `None` = not passed. Escapes the registered-
    /// worker check below for a small+ cell and is recorded on the capped
    /// cell's own `trace.inline_reason`.
    pub(crate) inline_reason: Option<String>,
    /// reflection-becomes-lesson D5: `--mistake "<what went wrong> — <what
    /// would have been better>"`, RAW — `None` = not passed. One line per
    /// cap/finish call, the same single-value discipline `--deviation` keeps.
    /// Read through `mailbox::read_mistake`, so the two-part rule has exactly
    /// one home.
    pub(crate) mistake: Option<String>,
    /// mistake-fix-at D1: `--fix-at <layer>`, the third required part of the
    /// mistake `--mistake` carries — one of `mailbox::FIX_AT_VALUES`, trimmed;
    /// `None` = not passed, which the door refuses by name. It is a FLAG of
    /// its own rather than a third segment of `--mistake` so the report's own
    /// `mistakes` objects get a key of the same name; a report item that
    /// spells all three on one line is read by the same door.
    pub(crate) fix_at: Option<String>,
    /// reflection-becomes-lesson D2: `--no-mistakes`, the explicit statement
    /// that this cell hit none. It is the OTHER half of the answer, and the
    /// reason silence and a clean run do not read alike.
    pub(crate) no_mistakes: bool,
    pub(crate) knowledge_used: Option<String>,
    pub(crate) no_knowledge_used: bool,
    pub(crate) principle_used: Option<String>,
    pub(crate) no_principle_used: bool,
    pub(crate) knowledge_wrong: Option<String>,
    /// wfl-1/D8: `--report <json-string>`, RAW — validated against the
    /// worker Result-form shape (finish_support.rs's `parse_report_flag`)
    /// before any write, then stored verbatim as `trace.report`. `None`
    /// means the flag was not passed on the command line; `cap_cell_from_flags`
    /// now REFUSES that case (D8: --report is required on every cap path)
    /// rather than silently leaving `trace.report` untouched.
    pub(crate) report: Option<String>,
    /// D3/D4: `--sync-ack "<reason>"`, RAW — escapes the sync door (ownership,
    /// applied_at, prediction) when non-empty. Stored on trace.sync_ack and
    /// appended to trace.deviations.
    pub(crate) sync_ack: Option<String>,
    pub(crate) from_job: Option<String>,
    pub(crate) proof_result: Option<String>,
    pub(crate) proof_reason: Option<String>,
}

/// wp-1: is `worker` (the cap's own `trace.worker`) a REGISTERED worker for
/// cell `id` — an entry in state.json's `workers[]` (the shape `bee state
/// worker add --nickname N --cell ID --tier T --status S` writes, see
/// verbs/state_group/workers.rs's `run_worker_add`) whose own `nickname`
/// matches `worker` AND whose own `cell` matches `id`? A missing/empty
/// `worker`, a missing/corrupt/non-array `workers` key, or a missing
/// state.json altogether all answer `false` — fail CLOSED, matching this
/// check's own "unless --inline-reason" contract (an unprovable registry is
/// never silently treated as satisfying the rule).
pub(crate) fn registered_worker_for_cell(root: &Path, id: &str, worker: Option<&str>) -> MR<bool> {
    let Some(worker) = worker else { return Ok(false) };
    let state = read_store_json(&bstate::state_path(root))?;
    let workers = match state.as_ref().and_then(|s| s.get("workers")) {
        Some(Value::Array(a)) => a,
        _ => return Ok(false),
    };
    Ok(workers.iter().any(|w| {
        js_truthy(w)
            && matches!(w.get("nickname"), Some(Value::String(n)) if n == worker)
            && matches!(w.get("cell"), Some(Value::String(c)) if c == id)
    }))
}

pub(crate) fn counted_tiny_files(paths: &[Value]) -> Vec<String> {
    paths
        .iter()
        .filter_map(|v| v.as_str())
        .map(|p| {
            let trimmed = p.trim();
            trimmed.strip_prefix("./").unwrap_or(trimmed)
        })
        .filter(|p| {
            !(p == &".bee"
                || p.starts_with(".bee/")
                || p.starts_with(".bee\\")
                || p == &"docs/history"
                || p.starts_with("docs/history/")
                || p.starts_with("docs\\history\\"))
        })
        .map(str::to_string)
        .collect()
}

pub(crate) fn cap_flags_with_report_file(
    mut cap_flags: CapFlags,
    file: Option<&str>,
    finish: bool,
) -> MR<CapFlags> {
    let Some(file) = file else { return Ok(cap_flags) };
    if cap_flags.report.is_some() {
        return Err(Fail::Thrown(format!(
            "{}: --report and --report-file are exclusive (FIX: pass one of them)",
            if finish { "cells finish" } else { "cells cap" }
        )));
    }
    cap_flags.report = Some(read_file_text(file, "report")?);
    Ok(cap_flags)
}

fn collect_refusal<T>(result: MR<T>, problems: &mut Vec<String>, fallback: T) -> MR<T> {
    match result {
        Err(Fail::Thrown(text)) => {
            problems.push(text);
            Ok(fallback)
        }
        other => other,
    }
}

fn combined_cap_refusal(id: &str, problems: &[String]) -> String {
    let prefix = format!("capCell: cell \"{id}\" refused — ");
    let mut text = format!("capCell: cell \"{id}\" needs {} answer(s) before it caps:", problems.len());
    for problem in problems {
        text.push_str("\n- ");
        text.push_str(problem.strip_prefix(&prefix).unwrap_or(problem));
    }
    text
}

/// capCellFromFlags — the ONE cap door cap and finish share.
/// decision 13ce1858 (test-cadence-boundary D1): no test command runs here
/// anymore — the declared-test cwd split (`test_root`) this signature used
/// to carry is gone with it. Every read/write here is keyed at `root`, the
/// cell/claim store — always MAIN's.
pub(crate) fn cap_cell_from_flags(root: &Path, f: &CapFlags, finish: bool) -> MR<Value> {
    cap_cell_with_origin(root, f, finish, None)
}

fn report_file_list(report: &Value) -> Vec<Value> {
    report
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(js_trim)
        .filter(|p| !p.is_empty())
        .map(|p| Value::String(p.to_string()))
        .collect()
}

fn paths_only_in(left: &[Value], right: &[Value]) -> Vec<Value> {
    let right: Vec<String> = right.iter().filter_map(Value::as_str).map(normalize_cell_path).collect();
    left.iter()
        .filter(|v| v.as_str().is_some_and(|p| !right.contains(&normalize_cell_path(p))))
        .cloned()
        .collect()
}

fn files_source_record(source: &str) -> Map<String, Value> {
    let mut record = Map::new();
    record.insert("source".into(), Value::String(source.to_string()));
    record
}

fn cap_cell_with_origin(
    root: &Path,
    f: &CapFlags,
    finish: bool,
    origin: Option<&str>,
) -> MR<Value> {
    let id = &f.id;
    // Pre-scan (see the pre-scan section header).
    prescan_claim(root, id)?;
    let commands = read_commands_slice(root)?;
    if !f.override_reason.is_empty() {
        delegate_only(load_taxonomy(root))?;
    }
    if finish {
        delegate_only(list_path_lease_records(root))?;
        delegate_only(read_holds_store(root))?;
    }
    // Cheap pre-checks BEFORE the (possibly long) test run.
    let existing = read_cell_norm(root, id)?;
    let Some(existing) = existing else {
        return Err(Fail::Thrown(format!("capCell: cell \"{id}\" not found.")));
    };
    let Value::Object(existing_map) = &existing else { return Err(Fail::Delegate) };
    match existing_map.get("status") {
        Some(Value::String(s)) if s == "capped" => {
            return Err(Fail::Thrown(format!("capCell: cell \"{id}\" is already capped.")))
        }
        Some(Value::String(s)) if s == "dropped" => {
            return Err(Fail::Thrown(format!("capCell: cell \"{id}\" was dropped.")))
        }
        _ => {}
    }
    delegate_only(merge_trace(existing_map.get("trace")))?;
    let planned_feature = existing_map.get("feature").and_then(Value::as_str).unwrap_or("");
    if let Some(why) = crate::verbs::state_group::plan_changed_refusal(root, planned_feature) {
        return Err(Fail::Thrown(format!("capCell: cell \"{id}\" refused — {why}")));
    }

    // frd-1: `--deviation` shape check, BEFORE the (possibly long) test run
    // and before any write — an empty or whitespace-only value is refused by
    // name; nothing is written on refusal, matching `--files a.js,b.js`-style
    // required-value checks elsewhere in this function.
    if let Some(raw) = &f.deviation
        && js_trim(raw).is_empty() {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — --deviation requires a non-empty value (a blank or whitespace-only line records nothing to trace.deviations)."
            )));
        }

    // D3/D4: `--sync-ack` shape check
    if let Some(raw) = &f.sync_ack
        && js_trim(raw).is_empty() {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — --sync-ack requires a non-empty value (a blank or whitespace-only reason cannot escape the sync door)."
            )));
        }

    // D8 (docs/history/test-doctrine/CONTEXT.md): `--report` is now
    // REQUIRED on every cap path — `cells cap` and `cells finish` share
    // this one door, so a cap left without a proof string would
    // grandfather itself as a permanent legacy record, the exact hole the
    // doors' proof-check exists to close. Shape check runs BEFORE the
    // (possibly long) test run and before any write — same "refuse before
    // doing real work" posture as `--deviation` above.
    let cell_verify = match existing_map.get("verify") {
        Some(Value::String(s)) => js_trim(s),
        _ => "",
    };
    let mut report_value: Value = match &f.report {
        Some(raw) => parse_report_flag(raw, cell_verify)?,
        None => {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — --report is required: a JSON object with keys outcome, tests, deviations (tests as a D8 proof string \"<command> — <result> — <scope reason>\", e.g. \"cargo test -p bee — green:unit — touched close.rs\"); `cells finish` fills commit and files when absent. FIX: pass --report '<json>' or --report-file <path> with outcome, tests, and deviations."
            )))
        }
    };

    // D4 (docs/history/pi-harness-workflow-parity/CONTEXT.md): compare the
    // parsed proof command with the approved cell verify command using exact
    // trimmed bytes. Descriptive proof text cannot replace the approved
    // verify command. Reject mismatches before any writes.
    let (proof_command, proof_result, proof_reason) = match report_value
        .get("tests")
        .and_then(|v| v.as_str())
        .and_then(|s| parse_tests_proof_for(s, cell_verify))
    {
        Some(tuple) => tuple,
        None => {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — --report key \"tests\" must be a proof string \"<command> — <result> — <scope reason>\". FIX: use the result that the check that ran shows: green:unit, green:static, green:live, or green:red-first. When no check ran and passed, do not cap: leave the cell open and report unverified with what is missing."
            )));
        }
    };
    let cap_mode = cap_proof_mode(&crate::state::read_config_value(root)).map_err(|why| {
        Fail::Thrown(format!("capCell: cell \"{id}\" refused — {why}"))
    })?;
    let mut would_refuse: Option<CapProofRule> = None;
    if let Some((rule, refusal)) = code_cap_check(
        root,
        id,
        &existing,
        &proof_command,
        report_value.get("tests").and_then(|v| v.as_str()).unwrap_or(""),
        cell_verify,
    ) {
        if cap_mode == CapProofMode::Enforce {
            return Err(Fail::Thrown(refusal));
        }
        would_refuse = Some(rule);
    }
    if js_trim(&proof_command) != cell_verify {
        return Err(Fail::Thrown(format!(
            "capCell: cell \"{id}\" refused — proof command \"{proof_command}\" does not match approved cell verify command \"{cell_verify}\". FIX: copy the cell's approved verify string verbatim as the proof command segment (before the first \" — \")."
        )));
    }
    if let Some(refusal) = design_cap_refusal(root, id, existing_map, &proof_reason) {
        return Err(Fail::Thrown(refusal));
    }

    if proof_result == "green:live" {
        let bases = evidence_bases(root, existing_map.get("feature").and_then(Value::as_str));
        if let Some(path) = cell_run::missing_evidence(&bases, &proof_reason) {
            let [worktree, _] = &bases;
            let looked = if worktree == root {
                root.display().to_string()
            } else {
                format!("{} and {}", worktree.display(), root.display())
            };
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — the green:live evidence path \"{path}\" does not exist or is empty, looked in {looked}; the proof line ends with that path and nothing else. {LIVE_PROOF_FIX}"
            )));
        }
    }

    // slp-advisor-nudge an-3 (9e5eda5b): the advisor-nudge response debt, at
    // the CAP. `bee close` and `bee worktree merge` carry the same arm, but
    // this one is the cell-level tooth — the obligation bites when the work
    // it is about tries to finish, not days later at the boundary.
    //
    // Every lane, exactly like the dissent door and unlike the judge one: the
    // nudge only exists because a supervisor wrote a record about this work,
    // so its existence is the gate. `cells cap` and `cells finish` share this
    // one function, so both refuse — a debt one of them could walk past would
    // be no debt at all.
    //
    // Placed with the cheap pre-checks, BEFORE the per-cell lock and before
    // any write: a refused cap leaves the cell exactly as it found it, the
    // same posture `--report` and `--deviation` above already keep.
    let cap_feature = match existing_map.get("feature") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    if let Some(refusal) = advisor_nudge_cap_refusal(root, id, &cap_feature)? {
        return Err(Fail::Thrown(refusal));
    }

    // D5 + D10 (docs/history/human-mailbox/CONTEXT.md): the departure door.
    // ARMED-ONLY, and read ONCE here so every branch below agrees about it —
    // a run that files no letter keeps the byte-identical flagless behaviour
    // dc6a2d26 promised, which is D10 in one line.
    let armed = mailbox::armed(root);
    if armed {
        departure_door(id, f, &report_value)?;
    }

    // reflection-becomes-lesson D5: read the mistakes answer ONCE, before any
    // write, and fill both sinks from it below. NOT armed-gated, unlike the
    // departure door above: `bee close` files its letter unconditionally, so
    // the answer it will ask for must be recorded unconditionally too.
    let mut problems: Vec<String> = Vec::new();
    let mistakes_answer = collect_refusal(read_mistakes_answer(id, f, &report_value), &mut problems, MistakesAnswer::Silent)?;

    let knowledge_used_answer = read_knowledge_used_answer(f, &report_value);
    let principles_used_answer = collect_refusal(read_principles_used_answer(root, id, f, &report_value), &mut problems, PrinciplesUsedAnswer::Silent)?;
    let knowledge_wrong_answer = read_knowledge_wrong_answer(f, &report_value);

    // decision 13ce1858 (test-cadence-boundary D1): the one test door used
    // to run the declared command HERE and refuse a red cap — that run and
    // its red-refusal path are gone, for both `cells finish` and
    // `cells cap` (no `!finish` guard ever separated them). D7 (docs/
    // history/test-doctrine/CONTEXT.md) retired the run at the boundary too:
    // `bee close` and `bee worktree merge` no longer spawn `commands.test`
    // either — they read the D8 proof string recorded on `trace.report`
    // instead (verbs/cells/proof.rs `feature_proof_check`). A cap is
    // commit-only proof — `declared` below only decides which legacy
    // sentinel (`boundary` vs `undeclared`) `trace.tests` itself still
    // records, at `:capped_at` time near the end of this function; nothing
    // here spawns a process, and the doors no longer read that field.
    let declared = commands
        .test
        .as_ref()
        .map(|list| list.iter().filter(|c| *c != NO_TEST_SENTINEL).cloned().collect::<Vec<_>>())
        .filter(|l| !l.is_empty());

    // D6 (hook-teeth CONTEXT.md) — the one-commit-per-cell trailer check.
    // Runs AFTER the test-green door above (a red run refuses first, same
    // cell — D7 sequencing) but BEFORE the per-cell lock, reading only
    // already-fetched state (`existing_map`, `f`), same posture as the
    // pre-checks above. D6 scopes this to `cells finish` alone — `cells cap`
    // (finish == false) never runs it, even for a non-empty files_changed.
    let mut filled = f.clone();
    let mut files_source = origin.map(files_source_record);
    let mut no_file_list = false;
    if finish {
        let feature = existing_map.get("feature").and_then(Value::as_str).filter(|s| !s.is_empty());
        let history_root = commit_trailer_history_root(root, feature);
        let git = cell_git_facts(&history_root, id);
        let tester = is_tester_cell(&existing);
        if filled.outcome.is_none() {
            filled.outcome = report_value.get("outcome").and_then(Value::as_str).map(str::to_string);
        }
        if filled.files_changed.is_empty() {
            filled.files_changed = report_file_list(&report_value);
        }
        let git_files: Vec<Value> = git
            .iter()
            .flat_map(|g| g.changed_files.iter().cloned().map(Value::String))
            .collect();
        let tester_said_none = tester && report_value.get("files").is_some();
        if filled.files_changed.is_empty() && !tester_said_none && !git_files.is_empty() {
            filled.files_changed = git_files.clone();
            files_source = Some(files_source_record("cell commits"));
        } else if !filled.files_changed.is_empty() && !git_files.is_empty() {
            let only_worker = paths_only_in(&filled.files_changed, &git_files);
            let only_commits = paths_only_in(&git_files, &filled.files_changed);
            if !only_worker.is_empty() || !only_commits.is_empty() {
                let record = files_source.get_or_insert_with(|| files_source_record("worker"));
                record.insert("only_worker".into(), Value::Array(only_worker));
                record.insert("only_commits".into(), Value::Array(only_commits));
            }
        }
        if let Value::Object(map) = &mut report_value {
            map.entry("commit").or_insert_with(|| {
                let absent = if f.commit_pending.is_some() { "pending" } else { "none" };
                Value::String(git.map_or_else(|| absent.to_string(), |g| g.head))
            });
            map.entry("files")
                .or_insert_with(|| Value::Array(filled.files_changed.clone()));
        }
        if filled.files_changed.is_empty() && !tester {
            no_file_list = true;
            problems.push(format!(
                "capCell: cell \"{id}\" refused — no file list: neither --files nor the report names a file, and no commit in the last {COMMIT_TRAILER_WINDOW} commit(s) of {} with the trailer \"{}\" changes one. FIX: commit the work with that trailer and run the finish again, or pass --files a.js,b.js.",
                history_root.display(),
                cell_commit_trailer(id),
            ));
        }
    }
    let f = &filled;

    if finish && !f.files_changed.is_empty() {
        let feature = match existing_map.get("feature") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        };
        // The history root to scan: THIS feature's granted worktree HEAD
        // history when one exists — necessary because `cells finish` for a
        // feature commonly runs from the MAIN checkout (bee-swarming's
        // worker convention) while the worker's own commits land on that
        // feature's WORKTREE branch, never on main; falling back to `root`
        // (an ordinary same-checkout feature, or no worktree split at all)
        // otherwise.
        let history_root = commit_trailer_history_root(root, feature);
        if !commit_trailer_present(&history_root, id) && f.commit_pending.is_none() {
            problems.push(format!(
                "capCell: cell \"{id}\" refused — one commit per cell: no commit in the last {COMMIT_TRAILER_WINDOW} commit(s) of {} carries the trailer \"{}\". Commit the work with that trailer, then retry \"bee cells finish --id {id}\" — or pass --commit-pending \"<reason>\" to finish anyway (the reason is stored on the cell's own trace.commit_pending).",
                history_root.display(),
                cell_commit_trailer(id),
            ));
        }
    }

    let mut proof_run = None;
    if matches!(proof_result.as_str(), "green:unit" | "green:red-first") {
        let feature = existing_map.get("feature").and_then(Value::as_str);
        match cell_run::cap_run_proof(root, feature, id, cell_verify, &f.files_changed) {
            Ok(proof) => proof_run = Some(proof),
            Err(reason) => problems.push(format!("capCell: cell \"{id}\" refused — {reason}. FIX: bee test --cell {id}")),
        }
    }

    // capCell (lib/cells.mjs) under the per-cell lock.
    let mut guard = acquire_named_lock(root, &format!("cells:{id}"))?;
    let seen_claim = read_claim_acquired_at(root, id);
    let saved = (|| -> MR<Value> {
        assert_not_archived(root, "capCell", id)?;
        let cell = read_cell_norm(root, id)?;
        let Some(cell) = cell else {
            return Err(Fail::Thrown(format!("capCell: cell \"{id}\" not found.")));
        };
        let Value::Object(mut cell_map) = cell else { return Err(Fail::Delegate) };
        let bc = resolve_declared_behavior_change(&cell_map);
        match cell_map.get("status") {
            Some(Value::String(s)) if s == "capped" => {
                return Err(Fail::Thrown(format!("capCell: cell \"{id}\" is already capped.")))
            }
            Some(Value::String(s)) if s == "dropped" => {
                return Err(Fail::Thrown(format!("capCell: cell \"{id}\" was dropped.")))
            }
            _ => {}
        }
        let cell_feature = cell_map.get("feature").and_then(Value::as_str).unwrap_or("");
        let class = crate::verbs::plan_group::route_class(root, cell_feature);
        if let Some(floor) = cell_proof_floor(&Value::Object(cell_map.clone()), class.as_deref())
            && !proof_clears_floor(root, Some(cell_feature), floor, &proof_result, &proof_reason) {
                let live_way = if floor == "green:red-first" {
                    " A test cell can also show green:live with a scope reason \"<feature>@<entry> — <path>\", where <path> is an evidence file that is not empty, never a URL."
                } else {
                    ""
                };
                problems.push(format!(
                    "capCell: cell \"{id}\" refused — its proof result \"{proof_result}\" is weaker than this cell's floor {floor}. Run the proof that {floor} asks for, or say why in a deviation and ask the leader. Never write a result that no run showed: the cell may stay open as unverified with the list of what is missing.{live_way}"
                ));
            }
        let mut trace = merge_trace(cell_map.get("trace"))?;
        trace = guard_claim_ownership(
            root,
            id,
            trace,
            "capCell",
            f.session_flag.as_deref(),
            f.force_ownership,
        )?;
        let judge_entries: Vec<Value> = match trace.get("semantic_judge") {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        let latest_judge = judge_entries.last().cloned();
        let latest_needs_revision = matches!(
            latest_judge.as_ref().filter(|l| js_truthy(l)).and_then(|l| l.get("verdict")),
            Some(Value::String(s)) if s == "NEEDS_REVISION"
        );
        if latest_needs_revision && f.override_reason.is_empty() {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" has a NEEDS_REVISION semantic-judge verdict — rework the cell and record a PASS verdict (bee cells judge-record), or cap with an audited override (bee cells cap --id {id} --override-judge \"<reason>\")."
            )));
        }
        if f.inline_reason.is_some() && touches_code(&Value::Object(cell_map.clone())) {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — an inline cap (--inline-reason) is not allowed on a code-touching cell: a dispatched worker writes the code, and that worker never accepts its own work. FIX: dispatch the cell with `bee dispatch prepare --claim`, then cap it from that worker."
            )));
        }
        let lane = match cell_map.get("lane") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let tester_without_file = f.files_changed.is_empty() && is_tester_cell(&Value::Object(cell_map.clone()));
        if tester_without_file {
            let feature = cell_map.get("feature").and_then(Value::as_str);
            if let Some(commit) = evidence_bases(root, feature).iter().find_map(|base| commit_with_trailer(base, id)) {
                return Err(Fail::Thrown(empty_tester_list_refusal(id, &commit)));
            }
        }
        if lane == "small" || lane == "standard" || lane == "high-risk" {
            if f.files_changed.is_empty() && !tester_without_file && !no_file_list {
                return Err(Fail::Thrown(format!(
                    "capCell: lane \"{lane}\" cell \"{id}\" requires non-empty files_changed (--files a.js,b.js) — record what the worker actually touched. A cell that changed nothing is a drop or a NOOP, not a cap."
                )));
            }
            // wp-1 (AGENTS.md "never zero execution workers"): from `small`
            // up, the cell's claiming worker (trace.worker) must be a
            // REGISTERED worker for THIS cell — an entry in state.json's
            // workers[] whose own `cell` names this id (the shape `bee
            // state worker add` writes). `tiny` never reaches this branch,
            // matching AGENTS.md's own carve-out ("a tiny cell may run
            // inline"). `--inline-reason` is the named-deviation escape,
            // recorded on the cap's own trace below.
            if f.inline_reason.is_none() {
                let worker = match trace.get("worker") {
                    Some(Value::String(w)) if !w.is_empty() => Some(w.as_str()),
                    _ => None,
                };
                if !registered_worker_for_cell(root, id, worker)? {
                    let worker_disp = worker.unwrap_or("unknown");
                    return Err(Fail::Thrown(format!(
                        "capCell: lane \"{lane}\" cell \"{id}\" refused — no registered execution worker: trace.worker \"{worker_disp}\" does not appear in state.json workers[] with cell \"{id}\" (AGENTS.md: cells from small up run through dispatched workers, never zero execution workers). FIX: registration rides on the dispatch that claims — have the orchestrator dispatch this cell with `bee dispatch prepare --claim`, which registers the worker as part of claiming it. A worker reading this from inside a granted worktree cannot self-register: `bee state worker add` is control-plane and refuses there, so it is the ORCHESTRATOR's move from the main checkout, not yours. Retry after it registers — or, if the dispatch genuinely did not claim, re-run with --inline-reason \"<why>\" to record the named deviation on this cap's own trace (trace.inline_reason)."
                    )));
                }
            }
        }
        if lane == "tiny" && f.inline_reason.is_none() {
            let worker = match trace.get("worker") {
                Some(Value::String(w)) if !w.is_empty() => Some(w.as_str()),
                _ => None,
            };
            if !registered_worker_for_cell(root, id, worker)? {
                let counted = counted_tiny_files(&f.files_changed);
                if counted.len() > 1 {
                    let count = counted.len();
                    let counted_disp = counted.join(", ");
                    return Err(Fail::Thrown(format!(
                        "capCell: lane \"tiny\" cell \"{id}\" refused — {count} counted files changed ({counted_disp}). Bound: tiny = one hand-authored file plus mechanical companions only. Reroute: `bee route --set --lane small ...`, then dispatch the next cell with `bee dispatch prepare --claim`. Escape: re-run with --inline-reason \"<why>\" to record the named deviation on this cap's own trace (trace.inline_reason)."
                    )));
                }
            }
        }
        if lane == "high-risk" && f.outcome.as_deref().map(|o| js_trim(o).is_empty()).unwrap_or(true) {
            return Err(Fail::Thrown(format!(
                "capCell: high-risk cell \"{id}\" requires an outcome summary."
            )));
        }
        cell_map.insert("status".into(), Value::String("capped".into()));
        trace.insert("files_changed".into(), Value::Array(f.files_changed.clone()));
        match &proof_run {
            Some(proof) => trace.insert("proof_run".into(), proof.clone()),
            None => trace.remove("proof_run"),
        };
        match &files_source {
            Some(record) => trace.insert("files_source".into(), Value::Object(record.clone())),
            None => trace.remove("files_source"),
        };
        let knowledge_delta: Vec<Value> = f
            .files_changed
            .iter()
            .filter(|v| v.as_str().is_some_and(|p| normalize_cell_path(p).starts_with("docs/knowledge/")))
            .cloned()
            .collect();
        trace.insert("knowledge_delta".into(), Value::Array(knowledge_delta));
        // D5/D10: while ARMED, D5's explicit "followed the plan" statement
        // is a statement ABOUT deviations, never one of them. It is lifted
        // out of every source into `trace.plan_followed` below, because
        // `trace.deviations` is what `bee knowledge promote` mines for
        // patterns and a line saying nothing happened would teach it a
        // pattern out of silence. Unarmed, NOTHING here changes: every line
        // is appended exactly as dc6a2d26 appended it (D10).
        let mut plan_followed = false;
        let mut lift_plan_followed = |value: &Value| -> bool {
            let stated = armed
                && matches!(mailbox::read_departure(value), mailbox::DeparturePart::PlanFollowed);
            plan_followed = plan_followed || stated;
            stated
        };
        // frd-1: `--deviations-file` first (unchanged order), then the
        // single `--deviation` line, already validated non-empty above —
        // both may be passed together, each contributes its own lines.
        let mut deviations: Vec<Value> = Vec::new();
        for entry in &f.deviations {
            if !lift_plan_followed(entry) {
                deviations.push(entry.clone());
            }
        }
        if let Some(raw) = &f.deviation {
            let trimmed = js_trim(raw);
            if !trimmed.is_empty() {
                let line = Value::String(trimmed.to_string());
                if !lift_plan_followed(&line) {
                    deviations.push(line);
                }
            }
        }
        // dol-1: last, the worker's OWN structured deviations — the
        // `deviations` array of the validated `--report` object below.
        // `parse_report_flag` already proved it is an array, so this reads
        // it, never re-validates or re-parses the raw flag. A deviation the
        // worker recorded structurally used to reach only `trace.report`,
        // which `bee knowledge promote` never reads (it mines
        // `trace.deviations` alone), so the lesson stayed invisible until
        // someone hand-copied it into `--deviation`. This is a UNION, never
        // a move: `trace.report` keeps its verbatim copy (D8, below).
        //
        // The two sources stay SYMMETRIC. A string entry is trimmed and an
        // empty one dropped, exactly as `--deviation` above; anything else
        // passes through VERBATIM, exactly as a `--deviations-file` entry
        // already does. Mining reads a non-string entry fine — knowledge's
        // own `deviation_text` has a first-class `{type, description}` arm,
        // and a live cell already carries that shape from a deviations-file
        // — so skipping one here would leave this cell's own defect alive
        // in one branch: dropped silently on the report side, mined on the
        // file side. Tolerated rather than refused, because a refusal would
        // block a cap mid-flight over a shape that has never occurred.
        // Dedup is by that same `deviation_text` rendering rather than raw
        // equality, so an object and the string it renders to count as ONE
        // deviation; the earlier source keeps its place and its form.
        if let Some(Value::Array(reported)) = report_value.get("deviations") {
            for entry in reported {
                let candidate = match entry {
                    Value::String(raw) => {
                        let trimmed = js_trim(raw);
                        if trimmed.is_empty() {
                            continue;
                        }
                        Value::String(trimmed.to_string())
                    }
                    other => other.clone(),
                };
                // D5/D10: the plan-followed statement is lifted here too,
                // for the same reason and on the same armed-only terms.
                if lift_plan_followed(&candidate) {
                    continue;
                }
                let text = deviation_text(&candidate);
                if !deviations.iter().any(|d| deviation_text(d) == text) {
                    deviations.push(candidate);
                }
            }
        }
        // D3/D4: --sync-ack reason recorded on trace.sync_ack and appended to trace.deviations
        if let Some(raw) = &f.sync_ack {
            let trimmed = js_trim(raw);
            if !trimmed.is_empty() {
                trace.insert("sync_ack".into(), Value::String(trimmed.to_string()));
                let ack_line = format!("sync-ack: {trimmed}");
                if !deviations.iter().any(|d| matches!(d, Value::String(s) if s == &ack_line)) {
                    deviations.push(Value::String(ack_line));
                }
            }
        }
        trace.insert("deviations".into(), Value::Array(deviations));
        // D5: a cell that followed its plan SAID so, and the record keeps
        // the difference between "said nothing happened" and "said nothing".
        // Written only when the statement was actually made — an absent key
        // is an unarmed cap or a cap that recorded a departure instead.
        if plan_followed {
            trace.insert("plan_followed".into(), Value::Bool(true));
        }
        // reflection-becomes-lesson D5: SINK ONE — the answer on the cell's
        // own trace, beside `plan_followed` above and for the same reason. It
        // survives a resumed, compacted or handed-over session, which a
        // run-scoped record cannot, and it is what `bee close` reads when it
        // asks whether this feature's work ever said what went wrong.
        // `Silent` writes NOTHING: an absent key is the unanswered case, and
        // writing a false "clean" for it would be the silence D1 exists to
        // end, spelled as an answer.
        match &mistakes_answer {
            MistakesAnswer::Recorded(list) => {
                trace.insert(
                    "mistakes".into(),
                    Value::Array(
                        list.iter()
                            .map(|m| {
                                json!({
                                    "wrong": m.wrong,
                                    "better": m.better,
                                    "fix_at": m.fix_at,
                                })
                            })
                            .collect(),
                    ),
                );
            }
            MistakesAnswer::Clean => {
                trace.insert("no_mistakes".into(), Value::Bool(true));
            }
            MistakesAnswer::Silent => {}
        }
        match &knowledge_used_answer {
            KnowledgeUsedAnswer::Recorded(list) => {
                trace.insert(
                    "knowledge_used".into(),
                    Value::Array(
                        list.iter()
                            .map(|k| json!({"path": k.path, "changed": k.changed}))
                            .collect(),
                    ),
                );
            }
            KnowledgeUsedAnswer::None => {
                trace.insert("no_knowledge_used".into(), Value::Bool(true));
            }
            KnowledgeUsedAnswer::Silent => {}
        }
        match &principles_used_answer {
            PrinciplesUsedAnswer::Recorded(list) => {
                let (class, hints) = crate::verbs::drivers::cell_route(
                    root,
                    &Value::Object(cell_map.clone()),
                );
                let routed = crate::principles::routed_slugs(root, class.as_deref(), &hints);
                let chosen = crate::verbs::drivers::cell_skills(&Value::Object(cell_map.clone()));
                trace.insert(
                    "principles_used".into(),
                    Value::Array(
                        list.iter()
                            .map(|(slug, changed)| {
                                let mut entry = json!({"slug": slug, "changed": changed});
                                if !routed.contains(slug) && !chosen.contains(slug) {
                                    entry["off_route"] = Value::Bool(true);
                                }
                                entry
                            })
                            .collect(),
                    ),
                );
            }
            PrinciplesUsedAnswer::None => {
                trace.insert("no_principles_used".into(), Value::Bool(true));
            }
            PrinciplesUsedAnswer::Silent => {}
        }
        if !knowledge_wrong_answer.is_empty() {
            trace.insert(
                "knowledge_wrong".into(),
                Value::Array(
                    knowledge_wrong_answer
                        .iter()
                        .map(|k| json!({"path": k.path, "wrong": k.wrong}))
                        .collect(),
                ),
            );
        }
        trace.insert(
            "friction".into(),
            f.friction.clone().map(Value::String).unwrap_or(Value::Null),
        );
        trace.insert("behavior_change".into(), Value::Bool(bc));
        // D6: the --commit-pending reason, when passed — recorded so a cold
        // reader can see WHY this cap escaped the commit-trailer check
        // without re-deriving it from git history.
        if let Some(reason) = &f.commit_pending {
            trace.insert("commit_pending".into(), Value::String(reason.clone()));
        }
        // wp-1: the --inline-reason reason, when passed — recorded so a cold
        // reader can see WHY this small+ cap escaped the registered-worker
        // check without re-deriving it from state.json's workers[] history.
        if let Some(reason) = &f.inline_reason {
            trace.insert("inline_reason".into(), Value::String(reason.clone()));
        }
        // D8: the validated --report object — stored verbatim
        // (`parse_report_flag` already proved the exact five keys). Always
        // present now that --report is required on every cap path.
        let mut stored_report = report_value.clone();
        if let Some(Value::String(commit)) = report_value.get("commit") {
            let commit = commit.trim();
            if names_a_commit(commit)
                && let Some(pid) = crate::verbs::worktree::commit_patch_id(root, commit)
                    && let Value::Object(map) = &mut stored_report {
                        map.insert("patch_id".into(), Value::String(pid));
                    }
            if names_a_commit(commit)
                && let Some(lines) = commit_changed_lines(root, commit) {
                trace.insert("changed_lines".into(), Value::from(lines));
            }
        }
        trace.insert("report".into(), stored_report);
        let outcome_value = match &f.outcome {
            Some(o) if !js_trim(o).is_empty() => Value::String(o.clone()),
            _ => trace.get("outcome").cloned().unwrap_or(Value::Null),
        };
        trace.insert("outcome".into(), outcome_value);
        trace.insert("capped_at".into(), Value::String(utc_now()));
        // D4 (docs/history/pi-harness-workflow-parity/CONTEXT.md): store
        // replayable proof in four non-null structured trace fields so another
        // session can re-run the exact verify command.
        trace.insert("verify_command".into(), Value::String(proof_command.clone()));
        trace.insert("verify_output".into(), Value::String(proof_result.clone()));
        trace.insert("verify_passed".into(), Value::Bool(true));
        trace.insert("verification_evidence".into(), Value::String(proof_reason.clone()));
        // proof-honesty D4 (decision f4261145): store the optional baseline
        // on the cell trace beside the structured proof fields.
        if let Some(Value::String(b)) = report_value.get("baseline") {
            trace.insert("baseline".into(), Value::String(js_trim(b).to_string()));
        }
        if let Some(reaction) = report_value.get("reaction") {
            trace.insert("reaction".into(), reaction.clone());
        }
        for key in ["skipped", "unknowns", "found"] {
            if let Some(items) = report_value.get(key) {
                trace.insert(key.into(), items.clone());
            }
        }
        if let Some(Value::String(stopped)) = report_value.get("stopped") {
            trace.insert("stopped".into(), Value::String(js_trim(stopped).to_string()));
        }
        // fa-1: diff-vs-test advisory — the ONLY producer for this slot
        // since the E1 impact-registry check retired. Scoped to `cells
        // finish` alone (D6's own "finish only" posture): `cells cap`
        // (finish == false) never shells out to git here. Every earlier
        // door above (test-green, D6's commit-trailer check, the lane/
        // worker checks) already let this cap through, so the block below
        // can only ever ADD a line — it never refuses, and a git failure of
        // any kind is a silent skip (finish_support.rs's
        // diff_vs_test_advisory).
        let mut warnings: Vec<Value> = Vec::new();
        if finish {
            let feature = match cell_map.get("feature") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.as_str()),
                _ => None,
            };
            let advisory_root = commit_trailer_history_root(root, feature);
            let threshold = advisory_untested_lines_threshold(&bstate::read_config_raw(root));
            if let Some(line) = diff_vs_test_advisory(&advisory_root, id, threshold) {
                eprintln!("{line}");
                warnings.push(Value::String(line));
            }
        }
        trace.insert("warnings".into(), Value::Array(warnings));
        // D1a (cap record honesty): a cap never claims a test run it did not
        // perform. A declared-test repo records `boundary` — tests prove at
        // `bee close`/`bee worktree merge`, not here; the `undeclared`
        // sentinel is unchanged for a repo with no declared test command.
        // `trace.results`/`trace.ran_at` are no longer written at cap —
        // there is no run to point at.
        trace.insert(
            "tests".into(),
            Value::String(if declared.is_some() { "boundary" } else { "undeclared" }.into()),
        );

        // D3/D4: the sync door check (ownership, applied_at, prediction).
        // Skipped when a non-blank --sync-ack was passed.
        if f.sync_ack.as_deref().map(js_trim).unwrap_or("").is_empty() {
            let feature = match cell_map.get("feature") {
                Some(Value::String(s)) if !s.is_empty() => Some(s.as_str()),
                _ => None,
            };
            let history_root = commit_trailer_history_root(root, feature);
            let mut touched_set: Vec<String> = Vec::new();
            if !tester_without_file
                && let Some(files) = cell_commit_files(&history_root, id) {
                touched_set = files;
            }
            for f_val in &f.files_changed {
                if let Some(s) = f_val.as_str() {
                    let norm = normalize_cell_path(s);
                    if !norm.is_empty() && !touched_set.contains(&norm) {
                        touched_set.push(norm);
                    }
                }
            }
            if let Some(refusal) = sync_refusal(root, &history_root, &cell_map, &touched_set) {
                problems.push(refusal);
            }
            // D3/D4: legacy cell predates affects_skills — check (c) is
            // skipped by `sync_refusal` for it. Only worth a deviation line
            // when it actually mattered — the touched set carries a
            // skills/** path, so a non-legacy cell would have had its
            // prediction checked here. A cell that never touches skills/
            // stays byte-identical to a pre-koh-5 cap (a legacy cell that
            // predicted nothing, checked against nothing touched, has
            // nothing to make visible).
            if cell_map.get("affects_skills").is_none()
                && touched_set.iter().any(|p| path_under_root(p, "skills"))
                && let Some(Value::Array(devs)) = trace.get_mut("deviations") {
                    let legacy_line = "sync: no prediction on legacy cell";
                    if !devs.iter().any(|d| matches!(d, Value::String(s) if s == legacy_line)) {
                        devs.push(Value::String(legacy_line.to_string()));
                    }
                }
        }

        if !problems.is_empty() {
            return Err(Fail::Thrown(combined_cap_refusal(id, &problems)));
        }
        if !f.override_reason.is_empty() {
            let overrides: Vec<Value> = match trace.get("judge_overrides") {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            let mut entry = Map::new();
            entry.insert("overridden_at".into(), Value::String(utc_now()));
            entry.insert("reason".into(), Value::String(f.override_reason.clone()));
            match &latest_judge {
                None => {
                    entry.insert("last_verdict".into(), Value::Null);
                }
                Some(l) => if let Some(v) = l.get("verdict") {
                    entry.insert("last_verdict".into(), v.clone());
                },
            }
            let worker_disp = match trace.get("worker") {
                Some(w) if js_truthy(w) => jsjson::js_to_string(w),
                _ => "unknown".to_string(),
            };
            log_decision(
                root,
                &format!(
                    "«cells cap: cell \"{id}\" judge override by {worker_disp} — {}»",
                    f.override_reason
                ),
                "Audited cap over a NEEDS_REVISION (or absent) semantic-judge verdict (D-GHF-C, GH #27.5) — the verdict itself is never rewritten, only a judge_overrides marker appended.",
                &["cells", "judge"],
            )?;
            let mut next = overrides;
            next.push(Value::Object(entry));
            trace.insert("judge_overrides".into(), Value::Array(next));
        }
        match cell_usage(root, id) {
            Ok(usage) => {
                cell_map.insert("usage".into(), usage);
                cell_map.remove("usage_reason");
            }
            Err(reason) => {
                cell_map.insert("usage".into(), Value::Null);
                cell_map.insert("usage_reason".into(), Value::String(reason));
            }
        }
        cell_map.insert("trace".into(), Value::Object(trace));
        let cell_value = Value::Object(cell_map);
        write_cell(root, &cell_value)?;
        Ok(cell_value)
    })();
    guard.release();
    let mut saved = saved?;
    if let Some(rule) = would_refuse {
        let feature = saved.get("feature").and_then(Value::as_str).unwrap_or("").to_string();
        crate::audit::append(
            root,
            "cap-proof-would-refuse",
            &feature,
            Some(id),
            &format!("cell {id} capped under cells.cap_proof_mode observe; enforce would refuse: {}", rule.as_str()),
            "cells cap",
            None,
        )
        .map_err(|e| Fail::Thrown(format!("capCell: cell \"{id}\" capped but the cap-proof-would-refuse audit row failed: {e}")))?;
    }
    if let Err(reason) = crate::verbs::state_group::reconcile_capped_workers(root) {
        let reason_disp = match &reason {
            crate::verbs::reservations::Err2::Msg(m) => m.as_str(),
            crate::verbs::reservations::Err2::Ex => "internal error",
        };
        eprintln!(
            "bee cells cap: could not reconcile worker receipts ({reason_disp}) — worker statuses may be stale until the next merge."
        );
    }
    release_claim_file_best_effort(root, id, seen_claim.as_deref());
    if !finish {
        release_reservations_for_unclaimed_cell(root, id);
    }
    // D4 (human-mailbox): the cap is on disk and the claim is released —
    // this stop has HAPPENED, so its entry is appended now, not gathered
    // at the end of the run. Never refuses (D10), never conditional on
    // arming (D9). See `record_cap_in_mailbox`.
    record_cap_in_mailbox(root, f, &saved, &report_value, &mistakes_answer);
    // merge-ready-fact D1: the cap that leaves NOTHING outstanding for this
    // feature is the one moment bee can know the feature is finished in its
    // worktree, so this is where the stored fact is written. Everything about
    // it is fail-open (`set_after_cap` never returns an error): the cap above
    // is already committed to disk, and no failure to record a board-facing
    // convenience may turn a landed cap into a refusal.
    //
    // The answer rides the cap RESULT under `merge_ready` — `null` on every
    // arm that wrote nothing (an open sibling, no worktree grant, no record
    // for the feature), so the key's presence is stable and only its value
    // moves. The cell FILE is untouched: `write_cell` already ran above, and
    // this fact belongs to the feature, not the cell.
    let merge_ready = match saved.get("feature") {
        Some(Value::String(feature)) => {
            let feature = feature.clone();
            crate::verbs::workflow_store::merge_ready::set_after_cap(root, &feature, &utc_now())
        }
        _ => None,
    };
    if let Value::Object(map) = &mut saved {
        map.insert("merge_ready".into(), merge_ready.unwrap_or(Value::Null));
    }
    Ok(saved)
}

// ── the human mailbox: D4's three clean stops ──────────────────────────────
//
// plan.md deferred one question to this cell: "cap, feature close and blocker
// are three code paths; missing one silently truncates a letter." Traced
// outward from this file, and written down here for the cells that wire the
// two kinds hm-2 does not:
//
//   1. cap — `bee cells cap` and `bee cells finish` are ONE door.
//      `run_cap(finish)` (this file) parses the flags; with `finish == false`
//      it calls `cap_cell_from_flags(root, f, false)` directly, and with
//      `finish == true` it detours through `run_finish` ->
//      `finish_cap_and_release` (which re-roots the cell ledger onto the main
//      checkout and releases reservations afterwards) into
//      `cap_cell_from_flags(root, f, true)`. So ONE hook inside that function
//      covers both verbs, and that hook is `record_cap_in_mailbox` below —
//      the only stop wired today.
//   2. feature close — `bee close --feature <f>`: `verbs/drivers/close.rs`
//      `run_close` -> `close_handler(root, feature, dry_run, …)`. One door
//      too, but with a fork the cap has no equivalent of: `--dry-run` lists
//      the doors, writes nothing and stops nothing, so it must append
//      NOTHING. The entry belongs on the non-dry-run tail, once the doors
//      have passed. (D14's feature-close LETTER is phase 4; the feature-close
//      ENTRY is what `mailbox::KIND_FEATURE_CLOSE` is for.)
//   3. blocker — `bee cells block --id <id> --reason <why>`: `run_block`
//      (this file) -> `block_cell` -> `mutate_cell(root, id, "blockCell", …)`,
//      which writes `status: "blocked"` and `trace.blocked_reason` under the
//      per-cell lock. The stop is complete when `mutate_cell` returns the
//      cell, and the reason it just stored is the sentence's raw material.
//      WIRED, by `record_block_in_mailbox` below — and it is the only stop
//      that carries a D13 Needs-your-call item, because it is the only one
//      with something to ask. `cells dissent` at blocker severity shares the
//      mutation, not this hook: a dissent is a recorded disagreement the
//      orchestrator answers, not a run reaching the human.
//
// Deliberately NOT stops: `cells drop` (work abandoned, not done), `cells
// unclaim` and `cells reopen` (a claim moved; nothing finished), and
// `bee close --dry-run` above. A letter reports what a run DID.

/// D5 + D10 (docs/history/human-mailbox/CONTEXT.md): the departure door.
///
/// D5 narrows the free-form one-line `--deviation` of decision dc6a2d26 to
/// THREE required parts — what was done differently, why, and which kind,
/// the kind from `mailbox::DEPARTURE_KINDS` — and makes a cell that followed
/// its plan SAY so rather than leave the field empty. CONTEXT.md's own
/// reason: "Silence and nothing-happened must not read alike." An empty
/// field cannot be told apart from a worker who never looked, and the
/// letter's most-read section is where that difference decides whether the
/// human trusts the record at all.
///
/// D10 bounds it: this runs ONLY while the mailbox is armed for the run.
/// An unarmed cap never reaches here, so it keeps the byte-identical
/// flagless behaviour dc6a2d26 promised and every existing caller keeps
/// working. The narrowing is a rule for runs that file a letter, not a
/// retroactive rewrite of a published flag.
///
/// Three refusals, each naming the flag and the fix (frd-1's own posture),
/// and all of them BEFORE any write:
///
///   1. `--deviation` was passed but is neither statement — the free-form
///      line D5 stopped accepting.
///   2. A recorded deviation reaches for D5's parts and misses one, or names
///      a kind outside the closed four. A free-form note is NOT refused: D5
///      narrowed what a departure is, never what may be written down.
///   3. The cap states neither a departure nor its absence — D5's teeth.
fn departure_door(id: &str, f: &CapFlags, report: &Value) -> MR<()> {
    let kinds = mailbox::departure_kinds_line();
    let mut stated = false;

    // 1. The flag D5 narrows. Passed at all, it must BE one of the two
    //    statements.
    if let Some(raw) = &f.deviation {
        match mailbox::read_departure_line(js_trim(raw)) {
            mailbox::DeparturePart::Departure(_) | mailbox::DeparturePart::PlanFollowed => {
                stated = true
            }
            _ => {
                return Err(Fail::Thrown(format!(
                    "capCell: cell \"{id}\" refused — this run files a letter for the human, so --deviation must record D5's three parts: \"<what was done differently> {sep} <why> {sep} <kind>\", kind one of: {kinds}. If the plan was followed, say so: --deviation \"{plan}\".",
                    sep = mailbox::DEPARTURE_SEPARATOR.trim(),
                    plan = mailbox::PLAN_FOLLOWED,
                )))
            }
        }
    }

    // 2. Every recorded deviation: the `--deviations-file` entries first,
    //    then the worker's own `--report` entries — the same two sources,
    //    in the same order, the cap already unions into trace.deviations.
    let reported = report
        .get("deviations")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for entry in f.deviations.iter().chain(reported.iter()) {
        match mailbox::read_departure(entry) {
            mailbox::DeparturePart::Departure(_) | mailbox::DeparturePart::PlanFollowed => {
                stated = true
            }
            mailbox::DeparturePart::Malformed(problem) => {
                return Err(Fail::Thrown(format!(
                    "capCell: cell \"{id}\" refused — a recorded deviation states a departure but {problem}: a departure is what was done differently, why, and which kind, kind one of: {kinds}."
                )))
            }
            mailbox::DeparturePart::NotADeparture => {}
        }
    }

    // 3. D5's teeth: the cap must have SAID something.
    if !stated {
        return Err(Fail::Thrown(format!(
            "capCell: cell \"{id}\" refused — this run files a letter for the human, so the cap must say what it did off-plan or say that it did nothing off-plan (D5): pass --deviation \"<what> {sep} <why> {sep} <kind>\" with kind one of: {kinds}, or --deviation \"{plan}\" when the plan was followed. Silence and nothing-happened must not read alike.",
            sep = mailbox::DEPARTURE_SEPARATOR.trim(),
            plan = mailbox::PLAN_FOLLOWED,
        )));
    }
    Ok(())
}

/// reflection-becomes-lesson D1/D2/D5: what this cap says about mistakes.
///
/// ONE reading, for TWO sinks. The cap is the only writer of both the cell's
/// `trace` and the run's mailbox entry, so reading the flags and the report
/// once — here — is what makes it impossible for the two records to disagree
/// about whether this cell hit anything.
/// ONE recorded mistake, already through `mailbox::read_reflection`: what went
/// wrong, what would have been better, and mistake-fix-at D1's layer that
/// stops it coming back.
///
/// Named fields rather than a tuple because the third part made the tuple
/// unreadable at the two sinks — `(String, String, String)` says nothing about
/// which of the three is the layer, and both sinks write it by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mistake {
    pub wrong: String,
    pub better: String,
    pub fix_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MistakesAnswer {
    /// The cap was never asked and never said: no flag, and no `mistakes` key
    /// in the report. This is the case `bee close` refuses on — silence and a
    /// clean run must not read alike (D1).
    Silent,
    /// One or more mistakes, each already through `mailbox::read_reflection`.
    Recorded(Vec<Mistake>),
    /// The explicit clean-run statement (D2).
    Clean,
}

/// Read the mistakes answer out of the cap's flags and the worker's report.
///
/// Sources, in order: `--mistake`, then the report's `mistakes` array. A
/// PRESENT-but-empty `mistakes` array is an answer — the worker was asked and
/// said none — while an absent key is silence; that difference is the whole
/// point of D1's door, and it is why the key is optional at the report gate
/// and never defaulted here.
///
/// The three-part rule is NOT re-implemented: every line goes through
/// `mailbox::read_mistake`, which ends at the same `read_reflection` door
/// `bee mailbox reflect` uses. A line that misses a part is refused by the
/// words that door hands back — the only refusal this feature adds at the
/// cap, and it is unreachable from any caller that worked before it, because
/// all three spellings (`--mistake`, `--fix-at`, `"mistakes"`) were refused
/// outright as unknown until now.
///
/// `--mistake` and `--fix-at` are folded into ONE object here rather than
/// concatenated into a line, so a `--mistake` passed without `--fix-at`
/// reaches the door with an empty layer and is refused BY NAME (mistake-fix-at
/// D1) instead of being read as a two-part record the door never sees.
pub(crate) fn read_mistakes_answer(id: &str, f: &CapFlags, report: &Value) -> MR<MistakesAnswer> {
    let mut recorded: Vec<Mistake> = Vec::new();
    let mut asked = f.no_mistakes;
    let mut lines: Vec<Value> = Vec::new();
    if let Some(raw) = &f.mistake {
        let (wrong, better) = match raw.split_once(mailbox::MISTAKE_SEPARATOR) {
            Some((wrong, better)) => (wrong, better),
            None => (raw.as_str(), ""),
        };
        lines.push(json!({
            "wrong": wrong.trim(),
            "better": better.trim(),
            "fix_at": f.fix_at.as_deref().unwrap_or("").trim(),
        }));
    }
    if let Some(Value::Array(reported)) = report.get("mistakes") {
        asked = true;
        lines.extend(reported.iter().cloned());
    }
    for line in &lines {
        let (wrong, better, fix_at) = mailbox::read_mistake(line).map_err(|why| {
            Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — a recorded mistake is incomplete: {why}"
            ))
        })?;
        let mistake = Mistake { wrong, better, fix_at };
        if !recorded.contains(&mistake) {
            recorded.push(mistake);
        }
    }
    if !recorded.is_empty() {
        // A written mistake outranks the clean-run flag: the mistake is a fact
        // somebody wrote down, and the flag is a claim about the absence of
        // one. Nothing is refused over the contradiction — the cap's blast
        // radius stays at zero — and the record keeps the fact.
        return Ok(MistakesAnswer::Recorded(recorded));
    }
    if asked {
        return Ok(MistakesAnswer::Clean);
    }
    Ok(MistakesAnswer::Silent)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct KnowledgeUsed {
    pub(crate) path: String,
    pub(crate) changed: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum KnowledgeUsedAnswer {
    Silent,
    Recorded(Vec<KnowledgeUsed>),
    None,
}

pub(crate) fn read_knowledge_used_answer(f: &CapFlags, report: &Value) -> KnowledgeUsedAnswer {
    let mut asked = f.no_knowledge_used;
    let mut lines: Vec<Value> = Vec::new();
    if let Some(raw) = &f.knowledge_used {
        lines.push(Value::String(raw.clone()));
    }
    if let Some(Value::Array(reported)) = report.get("knowledge_used") {
        asked = true;
        lines.extend(reported.iter().cloned());
    }
    let mut recorded: Vec<KnowledgeUsed> = Vec::new();
    for line in &lines {
        let rendered = jsjson::js_to_string(line);
        let text = match line {
            Value::String(s) => js_trim(s),
            _ => js_trim(&rendered),
        };
        if text.is_empty() {
            continue;
        }
        let (path, changed) = match text.split_once(PROOF_SEPARATOR) {
            Some((path, changed)) => (js_trim(path), js_trim(changed)),
            None => (text, ""),
        };
        if path.is_empty() {
            continue;
        }
        let entry = KnowledgeUsed { path: path.to_string(), changed: changed.to_string() };
        if !recorded.contains(&entry) {
            recorded.push(entry);
        }
    }
    if !recorded.is_empty() {
        return KnowledgeUsedAnswer::Recorded(recorded);
    }
    if asked {
        return KnowledgeUsedAnswer::None;
    }
    KnowledgeUsedAnswer::Silent
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PrinciplesUsedAnswer {
    Silent,
    Recorded(Vec<(String, String)>),
    None,
}

pub(crate) fn read_principles_used_answer(
    root: &Path,
    id: &str,
    f: &CapFlags,
    report: &Value,
) -> MR<PrinciplesUsedAnswer> {
    let mut asked = f.no_principle_used;
    let mut lines: Vec<String> = f.principle_used.iter().cloned().collect();
    if let Some(Value::Array(reported)) = report.get("principles_used") {
        asked = true;
        lines.extend(reported.iter().map(jsjson::js_to_string));
    }
    let mut recorded: Vec<(String, String)> = Vec::new();
    for line in &lines {
        let text = js_trim(line);
        let (slug, changed) = match text.split_once(PROOF_SEPARATOR) {
            Some((slug, changed)) => (js_trim(slug), js_trim(changed)),
            None => (text, ""),
        };
        if slug.is_empty() {
            continue;
        }
        if changed.is_empty() {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — principles_used entry \"{text}\" has an empty changed part. Write \"<slug> — <the decision it changed>\", or drop the entry if the principle changed nothing."
            )));
        }
        if !known_slugs(root).iter().any(|s| s == slug) {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — principles_used entry \"{text}\" names \"{slug}\", which is no row of the Principle homes index. Use a slug from the principles block (bee orient --class <class> lists them), or drop the entry."
            )));
        }
        let entry = (slug.to_string(), changed.to_string());
        if !recorded.contains(&entry) {
            recorded.push(entry);
        }
    }
    if !recorded.is_empty() {
        return Ok(PrinciplesUsedAnswer::Recorded(recorded));
    }
    if asked {
        return Ok(PrinciplesUsedAnswer::None);
    }
    Ok(PrinciplesUsedAnswer::Silent)
}

fn known_slugs(root: &Path) -> Vec<String> {
    crate::principles::all_principles(root).into_iter().map(|p| p.slug).collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct KnowledgeWrong {
    pub(crate) path: String,
    pub(crate) wrong: String,
}

pub(crate) fn read_knowledge_wrong_answer(f: &CapFlags, report: &Value) -> Vec<KnowledgeWrong> {
    let mut lines: Vec<Value> = Vec::new();
    if let Some(raw) = &f.knowledge_wrong {
        lines.push(Value::String(raw.clone()));
    }
    if let Some(Value::Array(reported)) = report.get("knowledge_wrong") {
        lines.extend(reported.iter().cloned());
    }
    let mut recorded: Vec<KnowledgeWrong> = Vec::new();
    for line in &lines {
        let rendered = jsjson::js_to_string(line);
        let text = match line {
            Value::String(s) => js_trim(s),
            _ => js_trim(&rendered),
        };
        if text.is_empty() {
            continue;
        }
        let (path, wrong) = match text.split_once(PROOF_SEPARATOR) {
            Some((path, wrong)) => (js_trim(path), js_trim(wrong)),
            None => (text, ""),
        };
        if path.is_empty() {
            continue;
        }
        let entry = KnowledgeWrong { path: path.to_string(), wrong: wrong.to_string() };
        if !recorded.contains(&entry) {
            recorded.push(entry);
        }
    }
    recorded
}

/// D4/D8/D9 (docs/history/human-mailbox/CONTEXT.md): record this cap as one
/// human-mailbox entry, THE MOMENT the cap lands.
///
/// Called after the cell file is written and the claim released — the stop
/// has happened, and nothing below may undo it. That ordering is the whole
/// point of D4's entry layer: a run that dies at 3am must still leave
/// everything up to the moment it died, so an entry is appended per stop
/// rather than gathered at the end of a run.
///
/// UNCONDITIONAL, by D9: every session appends its entries, attended or not.
/// Arming (`mailbox::armed`) decides only whether a letter is composed at the
/// end of the run — a session that starts attended and becomes an overnight
/// run must carry a complete record of its whole span, which it cannot do if
/// the appends waited for the arming answer.
///
/// FAIL-OPEN, by D10: `mailbox::record_stop` warns and returns. A cap in a
/// run that files no letter keeps the byte-identical behaviour it had before
/// this feature — nothing here refuses a cap, and no cap flag changes shape.
fn record_cap_in_mailbox(
    root: &Path,
    f: &CapFlags,
    capped: &Value,
    report: &Value,
    mistakes: &MistakesAnswer,
) {
    // The run is the SESSION's span (D9, D12 — see `mailbox::run_id`): the
    // caller's own session, resolved through the ordinary chain, and the
    // claim's recorded session when this process has no session of its own
    // (a cap typed in a plain shell for a cell a session claimed).
    let session = resolve_session_flag_env(f.session_flag.as_deref()).or_else(|| {
        match capped.get("trace").and_then(|t| t.get("claim_session")) {
            Some(Value::String(s)) if !js_trim(s).is_empty() => Some(js_trim(s).to_string()),
            _ => None,
        }
    });
    let run = mailbox::run_id(session.as_deref());

    // Everything below is already in hand — the cap invents nothing.
    let report_line = |key: &str| match report.get(key) {
        Some(Value::String(s)) if !js_trim(s).is_empty() => Some(js_trim(s).to_string()),
        _ => None,
    };
    let entry = mailbox::Entry {
        at: utc_now(),
        kind: mailbox::KIND_CAP.to_string(),
        // D8: the plain-language sentence is written HERE, at the moment of
        // the event, never at composition.
        what: mailbox::cap_sentence(
            f.outcome.as_deref(),
            capped.get("title").and_then(Value::as_str),
        ),
        files: f.files_changed.iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        commit: report_line("commit").filter(|c| names_a_commit(c)),
        // D8's proof line, exactly as the worker recorded it.
        proof: report_line("tests"),
        // D5: only a statement that already carries the three parts is a
        // departure — inventing a `why` or a `kind` for a free-form line
        // would be authoring, which D8 forbids. The `--deviation` flag is
        // read FIRST because it is the one an armed cap is refused without,
        // then the worker's own report entries, then any deviations-file
        // entry. The plan-followed statement is not a departure and reads as
        // none here, so the letter's departure section stays silent about a
        // cell that had nothing to report — which is the honest render.
        //
        // UNCONDITIONAL, like the rest of this entry (D9): the door above is
        // armed-only, but the READING is not, so an attended session that
        // becomes an overnight run still carries the departures it recorded
        // before it was armed.
        departure: f
            .deviation
            .as_deref()
            .and_then(mailbox::Departure::parse_line)
            .or_else(|| {
                report
                    .get("deviations")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                    .iter()
                    .chain(f.deviations.iter())
                    .find_map(mailbox::Departure::from_deviation)
            }),
        // D13's Needs-your-call items have no source at a cap: a cap records
        // finished work, and a question that blocks something is a blocker
        // (stop kind 2 above) or a gate. Empty rather than guessed.
        needs_you: Vec::new(),
        // letter-reflection: a mistake is written down by the agent through
        // `bee mailbox reflect`, at the moment it is noticed. A cap must not
        // guess one out of the work it just recorded — nor the layer that
        // would have fixed it (mistake-fix-at D1).
        better: None,
        fix_at: None,
        source: None,
        cells: Vec::new(),
    };
    mailbox::record_stop(root, &run, &entry);

    // reflection-becomes-lesson D5: SINK TWO — the same answer, in the run's
    // mailbox, appended from the SAME values the trace above was written
    // from. A reflection renders in the letter's own section; the clean-run
    // statement renders in no section at all (D2) and is stored only so the
    // record can tell a clean run from a run nobody asked.
    //
    // Fail-open like every other append (D10): `record_stop` warns and
    // returns, and a mailbox that cannot be written never turns a landed cap
    // into a refusal.
    match mistakes {
        MistakesAnswer::Recorded(list) => {
            for m in list {
                mailbox::record_stop(
                    root,
                    &run,
                    &mailbox::Entry::reflection(&utc_now(), &m.wrong, &m.better, &m.fix_at),
                );
            }
        }
        MistakesAnswer::Clean => {
            mailbox::record_stop(root, &run, &mailbox::Entry::no_mistakes(&utc_now()));
        }
        MistakesAnswer::Silent => {}
    }
}

pub(crate) fn cap_flags_from(flags: &rsv::Flags) -> Option<CapFlags> {
    let id = flags.req_str("id")?.to_string();
    let outcome = flags.truthy_str("outcome").map(str::to_string);
    let friction = flags.truthy_str("friction").map(str::to_string);
    let files_changed: Vec<Value> = flags
        .truthy_str("files")
        .map(|s| {
            s.split(',')
                .map(js_trim)
                .filter(|p| !p.is_empty())
                .map(|p| Value::String(p.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let override_reason = match opt_string_flag(flags, "override-judge")? {
        Some(s) => js_trim(&s).to_string(),
        None => String::new(),
    };
    let session_flag = opt_string_flag(flags, "session-id")?;
    // frd-1: raw (untrimmed) on purpose — `cap_cell_from_flags` refuses a
    // whitespace-only value by name instead of this probe silently treating
    // it as absent.
    let deviation = opt_string_flag(flags, "deviation")?;
    // reflection-becomes-lesson: raw (untrimmed), same posture as
    // `--deviation` above — `cap_cell_from_flags` names the problem itself
    // rather than this probe reading a blank line as "not passed".
    let mistake = opt_string_flag(flags, "mistake")?;
    // mistake-fix-at: raw, same posture as `--mistake` above — the door names
    // a blank layer rather than this probe reading it as "not passed".
    let fix_at = opt_string_flag(flags, "fix-at")?;
    let no_mistakes = bool_flag(flags, "no-mistakes")?;
    let knowledge_used = opt_string_flag(flags, "knowledge-used")?;
    let no_knowledge_used = bool_flag(flags, "no-knowledge-used")?;
    let principle_used = opt_string_flag(flags, "principle-used")?;
    let no_principle_used = bool_flag(flags, "no-principle-used")?;
    let knowledge_wrong = opt_string_flag(flags, "knowledge-wrong")?;
    let force_ownership = bool_flag(flags, "force-ownership")?;
    // D2's --fix-first convention: trimmed; empty/absent = None.
    let commit_pending = match opt_string_flag(flags, "commit-pending")? {
        Some(s) if !js_trim(&s).is_empty() => Some(js_trim(&s).to_string()),
        _ => None,
    };
    // wp-1: same --fix-first convention as --commit-pending above.
    let inline_reason = match opt_string_flag(flags, "inline-reason")? {
        Some(s) if !js_trim(&s).is_empty() => Some(js_trim(&s).to_string()),
        _ => None,
    };
    // wfl-1: raw (untrimmed, unparsed) on purpose — `cap_cell_from_flags`
    // owns the actual validation via `parse_report_flag`, same split
    // `--deviation`'s own probe takes above.
    let report = opt_string_flag(flags, "report")?;
    let sync_ack = opt_string_flag(flags, "sync-ack")?;
    let from_job = opt_string_flag(flags, "from-job")?;
    let proof_result = opt_string_flag(flags, "proof-result")?;
    let proof_reason = opt_string_flag(flags, "proof-reason")?;
    Some(CapFlags {
        id,
        outcome,
        friction,
        files_changed,
        deviations: Vec::new(), // filled inside dispatch (file read may throw)
        deviation,
        override_reason,
        mistake,
        fix_at,
        no_mistakes,
        knowledge_used,
        no_knowledge_used,
        principle_used,
        no_principle_used,
        knowledge_wrong,
        session_flag,
        force_ownership,
        commit_pending,
        inline_reason,
        report,
        sync_ack,
        from_job,
        proof_result,
        proof_reason,
    })
}

fn cell_usage(root: &Path, cell_id: &str) -> Result<Value, String> {
    let Ok(entries) = std::fs::read_dir(root.join(".bee").join("mailbox")) else {
        return Err("no herding mailbox: this cell ran in no herding job".into());
    };
    let mut jobs: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        let ReadJson::Parsed(job) = read_json(&entry.path().join("job.json")) else { continue };
        if job.get("cell_id").and_then(Value::as_str) == Some(cell_id) {
            jobs.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    if jobs.is_empty() {
        return Err("no herding job names this cell: no session is attributable to it".into());
    }
    jobs.sort();
    let mut models: Map<String, Value> = Map::new();
    let mut seen: Vec<String> = Vec::new();
    let mut counted_jobs: Vec<Value> = Vec::new();
    let mut missing = 0usize;
    for job in jobs {
        let transcript = match read_json(&root.join(".bee").join("mailbox").join(&job).join("activity.json")) {
            ReadJson::Parsed(a) => a
                .get("transcript_path")
                .and_then(Value::as_str)
                .map(|s| PathBuf::from(js_trim(s)))
                .filter(|p| p.exists()),
            _ => None,
        };
        let Some(rollup) = transcript.and_then(|t| crate::hooks::session_close::rollup_transcript(&t)) else {
            missing += 1;
            continue;
        };
        if seen.contains(&rollup.session_id) {
            continue;
        }
        seen.push(rollup.session_id.clone());
        counted_jobs.push(Value::String(job));
        for rows in [&rollup.models, &rollup.subagent_models] {
            let Value::Object(rows) = rows else { continue };
            for (name, row) in rows {
                let slot = models
                    .entry(name.clone())
                    .or_insert_with(|| json!({"new": 0.0, "cached": 0.0, "total": 0.0}));
                for key in ["new", "cached", "total"] {
                    let sum = slot[key].as_f64().unwrap_or(0.0) + crate::hooks::session_close::num_field(row, key);
                    slot[key] = json!(sum);
                }
            }
        }
    }
    if counted_jobs.is_empty() {
        return Err(format!(
            "herding job(s) named this cell but no readable session transcript ({missing} unreadable)"
        ));
    }
    let sum = |key: &str| -> f64 { models.values().map(|m| m[key].as_f64().unwrap_or(0.0)).sum() };
    Ok(json!({
        "new": sum("new"),
        "cached": sum("cached"),
        "total": sum("total"),
        "models": models,
        "jobs": counted_jobs,
    }))
}

pub(crate) fn cap_text(cell: &Value) -> String {
    let trace = cell.get("trace");
    let capped_at = trace.and_then(|t| t.get("capped_at"));
    let tests = trace.and_then(|t| t.get("tests"));
    let headline = format!(
        "Capped {} at {} (tests: {}).",
        js_string_or_undefined(cell.get("id")),
        js_string_or_undefined(capped_at),
        match tests {
            None | Some(Value::Null) => "not run".to_string(), // ?? 'not run'
            Some(v) => jsjson::js_to_string(v),
        }
    );
    let delta = match trace.and_then(|t| t.get("knowledge_delta")) {
        Some(Value::Array(items)) if !items.is_empty() => {
            format!("knowledge delta: {} file(s)", items.len())
        }
        _ => "knowledge delta: none".to_string(),
    };
    format!("{headline}\n{delta}")
}

/// `cells cap` stays on the narrow door (`dispatch`, `resolve_store_root`):
/// it refuses from a granted worktree exactly as it did before this cell.
/// `cells finish` is the one mutating verb ported onto the FULL door —
/// `run_finish` below — per wf-1's logged decision.
pub(crate) fn run_cap(finish: bool, flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let allowed: &[&str] = if finish { &FINISH_FLAGS } else { &CAP_FLAGS };
    if !rsv::keys_known(&flags, allowed) {
        return None;
    }
    let cap_flags = cap_flags_from(&flags)?;
    let deviations_file = opt_string_flag(&flags, "deviations-file")?;
    let report_file = opt_string_flag(&flags, "report-file")?;
    let cap_flags_owned = cap_flags;

    if finish {
        return run_finish(
            "cells finish",
            use_json,
            t0,
            cap_flags_owned,
            deviations_file,
            report_file,
        );
    }

    dispatch("cells cap", use_json, t0, move |ctx| {
        let mut cap_flags =
            cap_flags_with_report_file(cap_flags_owned, report_file.as_deref(), false)?;
        let root = ctx.root.clone();
        if let Some(file) = &deviations_file
            && !file.is_empty() {
                // `flags['deviations-file'] ? parse : []` — truthy only.
                cap_flags.deviations = parse_deviations_file(file)?;
            }
        let cell = cap_cell_from_flags(&root, &cap_flags, false)?;
        let text = cap_text(&cell);
        Ok(Out::Emit(cell, text, 0))
    })
}

/// `cells finish` (wf-1) — the FULL worktree door
/// (`crate::roots::resolve_store_root_worktree`), not the narrow one every
/// other mutating cells verb still uses: a granted worktree used to be
/// refused here by `emit_unsupported_root` (`Unsupported::GrantedWorktree`),
/// which inverted bee-swarming's cap-before-merge contract (a dispatched
/// worker could never cap the cell it just did; the orchestrator capped
/// after merge instead). Root split, per the logged decision:
///   * the cell record and its claim resolve at `StoreRoots::main_root()` —
///     one ledger, and the claim `finish` validates already lives there;
///   * reservation/hold release threads `StoreRoots::hold_topology()`
///     (main_root, holder) instead of the ordinary-only assumption
///     `release_reservations_for_agent` used to hardcode (holder `"main"`,
///     ledger at whatever `root` happened to be) — the un-ported piece
///     roots.rs:91-100 names as the reason cells stayed narrow.
///     From the MAIN checkout `roots.linked` is `None`, so `finish_topology`
///     answers `(root, Some((root, "main")))` — byte-identical to what the
///     narrow door produced before this cell. decision 13ce1858
///     (test-cadence-boundary D1): `finish_topology` used to also answer the
///     calling worktree's own root, the declared test command's cwd — dropped
///     with the per-cap test run itself; the cap no longer spawns that command
///     from either root.
fn run_finish(
    cmd: &'static str,
    use_json: bool,
    t0: Instant,
    cap_flags_owned: CapFlags,
    deviations_file: Option<String>,
    report_file: Option<String>,
) -> Option<ExitCode> {
    let cwd = std::env::current_dir().ok()?;
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, cmd, use_json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, cmd, use_json, t0)),
    };
    let (cells_root, topo) = finish_topology(&roots);
    let drift = check_manifest_drift(&cells_root);
    let ctx = rsv::Ctx {
        root: cells_root,
        cmd,
        use_json,
        t0,
        drift_changed: drift.manifest_changed,
        drift_hint: drift.hint,
    };
    let topo_ref = topo.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));
    let out = cap_flags_with_report_file(cap_flags_owned, report_file.as_deref(), true)
        .and_then(|cap_flags| {
            finish_cap_and_release(&ctx.root, topo_ref, cap_flags, deviations_file.as_deref())
        });
    rsv::finish(&ctx, to_r2(out))
}

/// `cells finish`'s cap + reservation-release core, split out of
/// `run_finish` so it is directly testable against explicit roots and
/// topology — no process cwd mutation, unsafe under parallel `cargo test`
/// and avoided everywhere else in this crate (reservations/tests.rs's
/// `reserve_exec`/`release_exec` are the same shape, tested the same way).
pub(crate) fn finish_cap_and_release(
    root: &Path,
    topo: Option<(&Path, &str)>,
    cap_flags_owned: CapFlags,
    deviations_file: Option<&str>,
) -> MR<Out> {
    let mut cap_flags = cap_flags_owned;
    if let Some(file) = deviations_file
        && !file.is_empty() {
            // `flags['deviations-file'] ? parse : []` — truthy only.
            cap_flags.deviations = parse_deviations_file(file)?;
        }
    let mut files_source: Option<&'static str> = None;
    let mut origin: Option<&'static str> = None;
    if let Some(job_id) = &cap_flags.from_job {
        if cap_flags.report.is_some() {
            return Err(Fail::Thrown(
                "cells finish: --from-job cannot be combined with --report (FIX: omit --report when capping from a job)".to_string(),
            ));
        }
        let proof_result = match &cap_flags.proof_result {
            Some(s) if !js_trim(s).is_empty() => js_trim(s),
            _ => {
                return Err(Fail::Thrown(
                    "cells finish: --from-job requires --proof-result <green:unit|green:static|green:live|green:red-first> (FIX: pass --proof-result)".to_string(),
                ));
            }
        };
        if !PROOF_RESULT_VALUES.contains(&proof_result) {
            return Err(Fail::Thrown(format!(
                "cells finish: --proof-result \"{proof_result}\" is invalid — must be one of: green:unit, green:static, green:live, green:red-first (FIX: pass a valid --proof-result)"
            )));
        }
        if !cap_flags.no_mistakes && cap_flags.mistake.is_none() {
            return Err(Fail::Thrown(
                "cells finish: --from-job requires a mistakes answer: pass --no-mistakes or --mistake \"<what went wrong> — <what would have been better>\" --fix-at <architecture|check|doctrine|none> (FIX: pass --no-mistakes or --mistake with --fix-at)".to_string(),
            ));
        }

        let bee_dir = root.join(".bee");
        let job_file = crate::herding::mailbox::job_path(&bee_dir, job_id);
        let job_raw = match std::fs::read_to_string(&job_file) {
            Ok(raw) => raw,
            Err(_) => {
                return Err(Fail::Thrown(format!(
                    "cells finish: job \"{job_id}\" not found (no job.json at {})",
                    job_file.display()
                )));
            }
        };
        let job_val: Value = serde_json::from_str(&job_raw).map_err(|e| {
            Fail::Thrown(format!(
                "cells finish: failed to parse {}: {e}",
                job_file.display()
            ))
        })?;

        if let Some(job_cell) = job_val.get("cell_id").and_then(Value::as_str)
            && job_cell != cap_flags.id {
                return Err(Fail::Thrown(format!(
                    "cells finish: job \"{job_id}\" is for cell \"{job_cell}\", but --id is \"{}\" (FIX: verify the job id or cell id)",
                    cap_flags.id
                )));
            }

        let job_cwd_str = job_val.get("cwd").and_then(Value::as_str).unwrap_or("");
        let job_cwd = Path::new(job_cwd_str);
        if job_cwd_str.is_empty() || !job_cwd.exists() || !job_cwd.is_dir() {
            return Err(Fail::Thrown(format!(
                "cells finish: job \"{job_id}\" working directory \"{job_cwd_str}\" does not exist (FIX: pass --report)"
            )));
        }

        let mbox_dir = crate::herding::mailbox::mailbox_dir(&bee_dir, job_id);
        let mut entries = Vec::new();
        if let Ok(dir_entries) = std::fs::read_dir(&mbox_dir) {
            for entry in dir_entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    entries.push(name);
                }
            }
        }
        let round = match crate::herding::mailbox::select_latest_round(&entries) {
            Ok(r) => r,
            Err(_) => {
                return Err(Fail::Thrown(format!(
                    "cells finish: no result file found for job \"{job_id}\" in {} (FIX: wait for the job or inspect the worker)",
                    mbox_dir.display()
                )));
            }
        };
        let res_path = crate::herding::mailbox::result_path(&bee_dir, job_id, round);
        let res_text = match std::fs::read_to_string(&res_path) {
            Ok(t) => t,
            Err(_) => {
                return Err(Fail::Thrown(format!(
                    "cells finish: could not read result file at {}",
                    res_path.display()
                )));
            }
        };
        let mailbox_result = match crate::herding::mailbox::parse_result_text(round, &res_text) {
            Ok(res) => res,
            Err(e) => {
                return Err(Fail::Thrown(format!(
                    "cells finish: failed to parse result file {}: {e}",
                    res_path.display()
                )));
            }
        };
        if mailbox_result.status != crate::herding::mailbox::MailboxStatus::Done {
            return Err(Fail::Thrown(format!(
                "cells finish: job \"{job_id}\" result status is not done (was {:?}) (FIX: wait for the job to complete or pass --report)",
                mailbox_result.status
            )));
        }

        let worker_proof = mailbox_result.proof.trim();
        let leader_reason = cap_flags.proof_reason.as_deref().unwrap_or("").trim();
        if worker_proof.is_empty() && leader_reason.is_empty() {
            return Err(Fail::Thrown(
                "cells finish: worker result proof text is empty (FIX: pass --proof-reason)".to_string(),
            ));
        }

        let cell_opt = read_cell_norm(root, &cap_flags.id)?;
        let cell_val = cell_opt.ok_or_else(|| {
            Fail::Thrown(format!("capCell: cell \"{}\" not found.", cap_flags.id))
        })?;
        let cell_verify = cell_val.get("verify").and_then(Value::as_str).unwrap_or("").trim();

        let tester_without_file = is_tester_cell(&cell_val) && mailbox_result.files_changed.is_empty();
        let git_facts = if tester_without_file {
            if let Some(commit) = commit_with_trailer(job_cwd, &cap_flags.id) {
                return Err(Fail::Thrown(empty_tester_list_refusal(&cap_flags.id, &commit)));
            }
            Some(GitFacts { head: "none".to_string(), changed_files: Vec::new() })
        } else {
            let feature = cell_val.get("feature").and_then(Value::as_str).filter(|s| !s.is_empty());
            match cell_git_facts(&commit_trailer_history_root(root, feature), &cap_flags.id) {
                Some(facts) => {
                    if mailbox_result.files_changed.is_empty() {
                        origin = Some("cell commits");
                    }
                    Some(facts)
                }
                None => {
                    if mailbox_result.files_changed.is_empty() {
                        origin = Some("branch diff, not sure");
                    }
                    let absent = if cap_flags.commit_pending.is_some() { "pending" } else { "unknown" };
                    read_job_git_facts(job_cwd, root)
                        .map(|facts| GitFacts { head: absent.to_string(), ..facts })
                }
            }
        };

        let report_json = report_from_job(
            &job_val,
            &mailbox_result,
            git_facts,
            cell_verify,
            proof_result,
            cap_flags.proof_reason.as_deref(),
        )
        .map_err(Fail::Thrown)?;

        files_source = Some(if mailbox_result.files_changed.is_empty() && !tester_without_file {
            if origin == Some("cell commits") { "cell commits" } else { "git fallback" }
        } else {
            "worker files_changed"
        });
        let parsed_report: Value = serde_json::from_str(&report_json).unwrap_or(Value::Null);
        if let Some(files_arr) = parsed_report.get("files").and_then(Value::as_array) {
            cap_flags.files_changed = files_arr.clone();
        }
        if cap_flags.outcome.is_none()
            && let Some(o) = parsed_report.get("outcome").and_then(Value::as_str) {
                cap_flags.outcome = Some(o.to_string());
            }
        cap_flags.report = Some(report_json);

        let job_names_cell = job_val.get("cell_id").and_then(Value::as_str) == Some(cap_flags.id.as_str());
        let cell_terminal = matches!(
            cell_val.get("status").and_then(Value::as_str),
            Some("capped" | "dropped")
        );
        let current_worker = cell_val
            .get("trace")
            .and_then(|t| t.get("worker"))
            .and_then(Value::as_str)
            .filter(|w| !w.is_empty());
        if job_names_cell && !cell_terminal && !registered_worker_for_cell(root, &cap_flags.id, current_worker)? {
            let cell_role = cell_val
                .get("role")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|r| !r.is_empty());
            crate::verbs::state_group::register_worker_for_cell(root, job_id, &cap_flags.id, cell_role)
                .map_err(Fail::Thrown)?;
            mutate_cell(root, &cap_flags.id, "cells finish", None, false, |cell_map| {
                let mut trace = merge_trace(cell_map.get("trace"))?;
                trace.insert("worker".into(), Value::String(job_id.clone()));
                cell_map.insert("trace".into(), Value::Object(trace));
                Ok(())
            })?;
            let feature = cell_val.get("feature").and_then(Value::as_str).unwrap_or("");
            let prev = current_worker.unwrap_or("none");
            let note = format!("adopted worker {job_id} from finished job (previous trace.worker: {prev})");
            crate::audit::append(
                root,
                "worker-adopt",
                feature,
                Some(&cap_flags.id),
                &note,
                "cells finish --from-job",
                None,
            )
            .map_err(|e| Fail::Thrown(format!("cells finish: failed to write worker-adopt audit row: {e}")))?;
        }
    }
    let cell = cap_cell_with_origin(root, &cap_flags, true, origin)?;

    // cells.finish: release every reservation the claiming agent holds.
    let agent = match cell.get("trace").and_then(|t| t.get("worker")) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    let cell_id = js_string_or_undefined(cell.get("id"));
    let mut released: Vec<String> = Vec::new();
    let mut release_failure: Option<(String, String)> = None;
    if let Some(agent) = &agent {
        match release_reservations_for_agent(topo, root, agent, &cell_id) {
            Ok(outcome) => released = outcome.paths,
            Err(Fail::Thrown(message)) => {
                release_failure = Some((
                    message,
                    format!("bee reservations release --agent {agent} --cell {cell_id} --json"),
                ));
            }
            Err(Fail::Delegate) => {
                // Pre-scanned; a mid-command race lands here (header
                // residual): report it as a release failure, never a
                // rollback of the already-committed cap.
                release_failure = Some((
                    "reservation store shape changed mid-command (unrepresentable natively)".to_string(),
                    format!("bee reservations release --agent {agent} --cell {cell_id} --json"),
                ));
            }
        }
    }
    let Value::Object(cell_map) = &cell else { return Err(Fail::Delegate) };
    let mut result = cell_map.clone();
    result.insert(
        "released".into(),
        Value::Array(released.iter().map(|p| Value::String(p.clone())).collect()),
    );
    if let Some((error, fix)) = &release_failure {
        let mut rf = Map::new();
        rf.insert("error".into(), Value::String(error.clone()));
        rf.insert("fix".into(), Value::String(fix.clone()));
        result.insert("release_failed".into(), Value::Object(rf));
    }
    if let Some(source) = files_source {
        result.insert("files_source".into(), Value::String(source.to_string()));
    }
    let knowledge_delta = match cell.get("trace").and_then(|t| t.get("knowledge_delta")) {
        Some(v) => v.clone(),
        None => Value::Array(Vec::new()),
    };
    result.insert("knowledge_delta".into(), knowledge_delta);
    let mut lines = vec![cap_text(&cell)];
    if let Some(source) = files_source {
        lines.push(format!("Files source: {source}."));
    }
    if let Some(record) = cell.get("trace").and_then(|t| t.get("files_source")) {
        let listed = |key: &str| {
            let paths: Vec<&str> = record
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if paths.is_empty() { "none".to_string() } else { paths.join(", ") }
        };
        if record.get("only_worker").is_some() {
            lines.push(format!(
                "Files differ from the cell commits, your list is kept — not in the commits: {}; in the commits but not listed: {}.",
                listed("only_worker"),
                listed("only_commits")
            ));
        }
    }
    lines.push(match (&release_failure, released.len()) {
        (Some((error, fix)), _) => {
            format!("Cap stands, but releasing reservations FAILED ({error}) — run: {fix}")
        }
        (None, 0) => "No active reservations to release.".to_string(),
        (None, n) => format!("Released {n} reservation(s): {}.", released.join(", ")),
    });
    lines.push("next: reply [DONE].".to_string());
    Ok(Out::Emit(Value::Object(result), lines.join("\n"), 0))
}

// ── block / drop / unclaim / reopen / tier ─────────────────────────────────

/// Shared frame: pre-scan, per-cell lock, read (Delegate on non-object),
/// mutate, write, optional claim clear.
pub(crate) fn mutate_cell(
    root: &Path,
    id: &str,
    verb_not_found: &str,
    archived_verb: Option<&str>,
    clear_claim_after: bool,
    mutate: impl FnOnce(&mut Map<String, Value>) -> MR<()>,
) -> MR<Value> {
    prescan_claim(root, id)?;
    let mut guard = acquire_named_lock(root, &format!("cells:{id}"))?;
    let seen_claim = read_claim_acquired_at(root, id);
    let saved = (|| -> MR<Value> {
        if let Some(verb) = archived_verb {
            assert_not_archived(root, verb, id)?;
        }
        let cell = read_cell_norm(root, id)?;
        let Some(cell) = cell else {
            return Err(Fail::Thrown(format!("{verb_not_found}: cell \"{id}\" not found.")));
        };
        let Value::Object(mut cell_map) = cell else { return Err(Fail::Delegate) };
        mutate(&mut cell_map)?;
        let value = Value::Object(cell_map);
        write_cell(root, &value)?;
        Ok(value)
    })();
    guard.release();
    let saved = saved?;
    if clear_claim_after {
        release_claim_file_best_effort(root, id, seen_claim.as_deref());
    }
    Ok(saved)
}

pub(crate) fn ownership_args(flags: &rsv::Flags) -> Option<(Option<String>, bool)> {
    Some((opt_string_flag(flags, "session-id")?, bool_flag(flags, "force-ownership")?))
}

pub(crate) fn run_block(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "reason", "session-id", "force-ownership"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let reason = flags.req_str("reason")?.to_string();
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells block", use_json, t0, move |ctx| {
        let root = ctx.root.clone();
        let cell = block_cell(&root, &id, &reason, session_flag.as_deref(), force)?;
        let text = format!("Blocked {}.", js_string_or_undefined(cell.get("id")));
        Ok(Out::Emit(cell, text, 0))
    })
}

/// `bee cells block`'s whole stop: the guarded mutation, then D4's mailbox
/// append. Extracted from `run_block` so the stop is reachable without a
/// dispatch context — the same shape `cap_cell_from_flags` already has, and
/// the reason the blocker letter can be proved end to end.
pub(crate) fn block_cell(
    root: &Path,
    id: &str,
    reason: &str,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    if js_trim(reason).is_empty() {
        return Err(Fail::Thrown("blockCell: a reason is required.".into()));
    }
    let root2 = root.to_path_buf();
    let id2 = id.to_string();
    let reason2 = reason.to_string();
    let session_owned = session_flag.map(str::to_string);
    let cell = mutate_cell(root, id, "blockCell", Some("blockCell"), true, move |cell_map| {
        let trace = merge_trace(cell_map.get("trace"))?;
        let trace = guard_claim_ownership(
            &root2,
            &id2,
            trace,
            "blockCell",
            session_owned.as_deref(),
            force,
        )?;
        // The blocked-status write itself lives in `apply_block_mutation`
        // (util.rs) — `cells dissent` at blocker severity arms the same
        // tooth, and one mutation with two callers is the only way the
        // status, the attempts row and the reason field cannot drift apart.
        apply_block_mutation(&root2, &id2, cell_map, trace, &reason2)
    })?;
    // D4 (human-mailbox): the stop is COMPLETE the moment `mutate_cell`
    // returns — `status: "blocked"` and the reason are on disk — so the
    // entry is appended now. Fail-open (`record_stop` warns and returns):
    // nothing about a letter may turn a recorded block into a refusal.
    record_block_in_mailbox(root, &cell, reason, session_flag);
    Ok(cell)
}

/// D4/D8/D9/D13 (docs/history/human-mailbox/CONTEXT.md): record this block as
/// one human-mailbox entry, THE MOMENT the block lands — and, unlike every
/// producer before it, with a Needs-your-call item.
///
/// It is the FIRST producer `mailbox::KIND_BLOCKER` has ever had. A cap
/// records finished work and a green feature close left nothing outstanding,
/// so both hard-code an empty item list and the letter's `Needs your call`
/// section has been dropped from every letter this repo has written. A block
/// is the opposite stop: the run stopped and something has to be answered
/// before it can go on, which is exactly what D13's item is for (D2(e) of
/// docs/history/slp-blind-lanes/CONTEXT.md — an unattended run's deadlock
/// channel).
///
/// EVERY PART IS ALREADY STORED. The sentence is the reason `cells block`
/// just wrote to `trace.blocked_reason`, verbatim; the item's id is the
/// cell's own id and what it blocks is the cell's own title. Nothing here
/// composes a second reason, and nothing states a fact the cell file does not
/// carry — D8's authorship ban reaches a producer exactly as hard as it
/// reaches the composing pass.
///
/// UNCONDITIONAL, by D9, and FAIL-OPEN, by D10 — the same posture as
/// `record_cap_in_mailbox` above, for the same reasons.
fn record_block_in_mailbox(root: &Path, blocked: &Value, reason: &str, session_flag: Option<&str>) {
    // The same run resolution the cap uses (D9, D12): the caller's own
    // session, then the claim's recorded session for a block typed in a plain
    // shell against a cell some session claimed.
    let session = resolve_session_flag_env(session_flag).or_else(|| {
        match blocked.get("trace").and_then(|t| t.get("claim_session")) {
            Some(Value::String(s)) if !js_trim(s).is_empty() => Some(js_trim(s).to_string()),
            _ => None,
        }
    });
    let run = mailbox::run_id(session.as_deref());
    let id = blocked.get("id").and_then(Value::as_str).unwrap_or_default();
    let entry = mailbox::Entry {
        at: utc_now(),
        kind: mailbox::KIND_BLOCKER.to_string(),
        // D8: the plain-language sentence is written HERE, at the moment of
        // the event, never at composition.
        what: mailbox::block_sentence(reason),
        // A block edited nothing and proved nothing — it is where the work
        // stopped. Empty rather than guessed.
        files: Vec::new(),
        commit: None,
        proof: None,
        // A block is not a departure from a plan (D5); it is the plan running
        // out of road.
        departure: None,
        needs_you: vec![mailbox::block_needs_you(
            id,
            blocked.get("title").and_then(Value::as_str),
            reason,
        )],
        // Only a reflection entry carries letter-reflection's second part
        // or mistake-fix-at's layer.
        better: None,
        fix_at: None,
        source: None,
        cells: Vec::new(),
    };
    mailbox::record_stop(root, &run, &entry);
}

pub(crate) fn drop_cell(
    root: &Path,
    id: &str,
    reason: &str,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    if js_trim(reason).is_empty() {
        return Err(Fail::Thrown("dropCell: a reason is required.".into()));
    }
    let root2 = root.to_path_buf();
    let id2 = id.to_string();
    let reason2 = reason.to_string();
    let session_flag = session_flag.map(str::to_string);
    mutate_cell(root, id, "dropCell", Some("dropCell"), true, move |cell_map| {
        let trace = merge_trace(cell_map.get("trace"))?;
        let mut trace = guard_claim_ownership(
            &root2,
            &id2,
            trace,
            "dropCell",
            session_flag.as_deref(),
            force,
        )?;
        cell_map.insert("status".into(), Value::String("dropped".into()));
        trace.insert("dropped_reason".into(), Value::String(reason2.clone()));
        cell_map.insert("trace".into(), Value::Object(trace));
        Ok(())
    })
}

pub(crate) fn run_drop(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "reason", "session-id", "force-ownership"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let reason = flags.req_str("reason")?.to_string();
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells drop", use_json, t0, move |ctx| {
        let cell = drop_cell(&ctx.root, &id, &reason, session_flag.as_deref(), force)?;
        let text = format!("Dropped {}.", js_string_or_undefined(cell.get("id")));
        Ok(Out::Emit(cell, text, 0))
    })
}

pub(crate) fn run_unclaim(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "session-id", "force-ownership"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells unclaim", use_json, t0, move |ctx| {
        let root = ctx.root.clone();
        let cell = unclaim_cell(&root, &id, session_flag.as_deref(), force)?;
        let text = format!("Unclaimed {} — back to open.", js_string_or_undefined(cell.get("id")));
        Ok(Out::Emit(cell, text, 0))
    })
}

/// cells.mjs `unclaimCell(root, id, {sessionId, forceOwnership})`.
///
/// pub(crate) since the `dispatch prepare --claim` port: bee.mjs's
/// claimAndReserveForDispatch calls this as the SECOND rung of its unwind
/// ladder when a reservation conflicts, so the conflict refusal can promise
/// "the claim was unwound and state restored as found".
pub(crate) fn unclaim_cell(
    root: &Path,
    id: &str,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    let root = root.to_path_buf();
    let id = id.to_string();
    {
        let root2 = root.clone();
        let id2 = id.clone();
        let session_flag = session_flag.map(str::to_string);
        // unclaimCell has NO assertNotArchived (an archived cell reads as
        // capped/dropped and takes the not-claimed refusal instead).
        let cell = mutate_cell(&root, &id, "unclaimCell", None, true, move |cell_map| {
            refuse_parked("unclaimCell", &id2, cell_map.get("status"), cell_map.get("trace"))?;
            let claimed = matches!(cell_map.get("status"), Some(Value::String(s)) if s == "claimed");
            if !claimed {
                return Err(Fail::Thrown(format!(
                    "unclaimCell: cell \"{id2}\" is \"{}\", not \"claimed\" — only a claimed cell can be unclaimed (returned to open). For a capped/blocked/dropped cell use bee cells reopen.",
                    js_string_or_undefined(cell_map.get("status"))
                )));
            }
            let trace = merge_trace(cell_map.get("trace"))?;
            let trace = guard_claim_ownership(
                &root2,
                &id2,
                trace,
                "unclaimCell",
                session_flag.as_deref(),
                force,
            )?;
            cell_map.insert("status".into(), Value::String("open".into()));
            cell_map.insert("trace".into(), Value::Object(release_trace(trace)));
            Ok(())
        })?;
        // merge-ready-fact D2: the feature just grew an open cell again, so
        // it is no longer finished. Fail-open, and after the status flip —
        // the next last-cap re-sets the fact with a fresh `since`.
        clear_merge_ready_for(&root, &cell);
        release_reservations_for_unclaimed_cell(&root, &id);
        Ok(cell)
    }
}

pub(crate) fn release_reservations_for_unclaimed_cell(root: &Path, cell_id: &str) {
    let Some(root_s) = root.to_str() else { return; };
    let Ok(records) = list_path_lease_records(root) else { return; };
    let mut agents: Vec<String> = Vec::new();
    for rec in &records {
        if !matches!(rec.get("workflow_id"), Some(Value::String(c)) if c == cell_id) {
            continue;
        }
        if let Some(Value::String(ws)) = rec.get("workspace_id")
            && let Some(agent) = ws.strip_prefix("agent:")
                && !agents.iter().any(|a| a == agent) {
                    agents.push(agent.to_string());
                }
    }
    let topology = match resolve_store_root_worktree(root) {
        RootsWt::Go(roots) => roots.hold_topology(),
        _ => None,
    };
    let topo = topology.as_ref().map(|(m, h)| (m.as_path(), h.as_str()));
    for agent in &agents {
        let _ = rsv::release_reservations_for_agent(topo, root_s, agent, Some(cell_id));
    }
}

/// merge-ready-fact D2's one shared line for the reopen paths: drop the
/// feature's stored merge-ready fact once a cell of it is open again. Never
/// returns anything — a reopen's own result and exit code are untouched.
pub(crate) fn clear_merge_ready_for(root: &Path, cell: &Value) {
    if let Some(Value::String(feature)) = cell.get("feature") {
        crate::verbs::workflow_store::merge_ready::clear(root, feature);
    }
}

pub(crate) fn run_reopen(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "reason", "session-id", "force-ownership"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let reason = flags.req_str("reason")?.to_string();
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells reopen", use_json, t0, move |ctx| {
        let cell = reopen_cell(&ctx.root, &id, &reason, session_flag.as_deref(), force)?;
        let text = format!("Reopened {} — back to open.", js_string_or_undefined(cell.get("id")));
        Ok(Out::Emit(cell, text, 0))
    })
}

pub(crate) fn reopen_cell(
    root: &Path,
    id: &str,
    reason: &str,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    if js_trim(reason).is_empty() {
        return Err(Fail::Thrown("reopenCell: a reason is required.".into()));
    }
    let root2 = root.to_path_buf();
    let id2 = id.to_string();
    let reason2 = reason.to_string();
    let session_flag = session_flag.map(str::to_string);
    let cell = mutate_cell(root, id, "reopenCell", Some("reopenCell"), true, move |cell_map| {
        match cell_map.get("status") {
            Some(Value::String(s)) if s == "open" => {
                return Err(Fail::Thrown(format!(
                    "reopenCell: cell \"{id2}\" is already \"open\"."
                )))
            }
            Some(Value::String(s)) if s == "claimed" => {
                return Err(Fail::Thrown(format!(
                    "reopenCell: cell \"{id2}\" is \"claimed\" — use bee cells unclaim to release the claim back to open."
                )))
            }
            status => refuse_parked("reopenCell", &id2, status, cell_map.get("trace"))?,
        }
        let trace = merge_trace(cell_map.get("trace"))?;
        let trace = guard_claim_ownership(
            &root2,
            &id2,
            trace,
            "reopenCell",
            session_flag.as_deref(),
            force,
        )?;
        cell_map.insert("status".into(), Value::String("open".into()));
        let mut trace = release_trace(trace);
        trace.insert("blocked_reason".into(), Value::Null);
        trace.insert("dropped_reason".into(), Value::Null);
        trace.insert("reopened_at".into(), Value::String(utc_now()));
        trace.insert("reopened_reason".into(), Value::String(reason2.clone()));
        cell_map.insert("trace".into(), Value::Object(trace));
        Ok(())
    })?;
    clear_merge_ready_for(root, &cell);
    Ok(cell)
}

// ── the escalation ration (D3, decision 0012; rehomed by D5, store 97ce5225) ──
//
// "Keep ceiling scarce" (decision 0012) already backs `bee status`'s
// ceiling-scarcity line — status_full/cells.rs's `tier_mix` computes the
// SAME share this refusal checks. `tier_mix` takes a `status_full::Ctx`
// whose fields are private to that module (and that module is out of this
// cell's file reservation), so the formula is re-derived here rather than
// imported. This is a LIFT, not a second implementation — one membership
// test, one formula — following the precedent
// hooks/session_preamble/store.rs's own `ceiling_scarcity_warning` set for
// the identical "may not edit that file" boundary.
//
// WHAT D5 MOVED, AND WHAT IT DELIBERATELY DID NOT.
//
// Unchanged in force: the threshold (`CEILING_SHARE_REFUSAL_MAX`, still
// 0.4), the strictly-over comparison, the `--reason` override, the blank
// reason that is not an override, and the persisted reason on the cell's
// trace — now under `escalation_reason` (D4, store `97ce5225`). The key was
// `tier_reason` until the tier retirement; it moved WITH its surfaces, in
// one change: `docs/handbook/register.md` publishes the key and
// `bee cells backfill-roles` carries the stored records that already hold
// it. A rename that left either behind would be a migration half-done.
//
// Moved: WHICH cells count. It used to be `tier == "ceiling"`. It is now
// `cell_is_escalated` — the flag, with the legacy `tier: "ceiling"` spelling
// still counted so no store, migrated or not, can read as "nothing is
// marked" (validate.rs states that contract in full).
//
// Moved: the DENOMINATOR, and this one is a correction rather than a
// translation. It used to be "cells that recorded a tier at all", which was
// only ever a stand-in for "cells that carry the model selector" — `tier`
// was optional and 484 of 506 stored cells carried nothing. Under D7 `role`
// is REQUIRED, so no cell authored from here on carries a tier at all: a
// tier-shaped denominator would count 0 for every new feature, `share` would
// be 0.0, and the refusal could never fire again. The denominator is
// therefore the feature's cells, full stop. Every existing probe of this
// budget keeps its exact arithmetic, because in each of them every fixture
// is a cell of the feature.

/// D3 (counter-teeth) / decision 0012 — no more than 40% of a feature's
/// cells may be escalated onto the session model without a named `--reason`
/// override. Exactly 40% is allowed; strictly over refuses.
pub(crate) const CEILING_SHARE_REFUSAL_MAX: f64 = 0.4;

struct EscalationShare {
    escalated: i64,
    cells: i64,
    share: f64,
}

/// The escalated share of `feature`'s cells (the whole store when `feature`
/// is absent — matching `tier_mix`'s own null-feature behavior) AFTER a
/// hypothetical escalation decision on `exclude_id`. `exclude_id` is dropped
/// from the scan first so the cell being assigned is counted exactly once,
/// under its NEW marking rather than its old one.
fn escalation_share_after(
    root: &Path,
    feature: Option<&str>,
    exclude_id: &str,
    escalated_now: bool,
) -> MR<EscalationShare> {
    let cells = list_cells(root, feature, None).map_err(|_| Fail::Delegate)?;
    let (mut escalated, mut counted) = (0i64, 0i64);
    for cell in &cells {
        if matches!(cell.get("id"), Some(Value::String(cid)) if cid == exclude_id) {
            continue;
        }
        counted += 1;
        if cell_is_escalated(cell) {
            escalated += 1;
        }
    }
    counted += 1; // the cell being assigned, counted under its new marking
    if escalated_now {
        escalated += 1;
    }
    // `counted` is never 0: the assigning cell is always in it.
    let share = if counted > 0 { escalated as f64 / counted as f64 } else { 0.0 };
    Ok(EscalationShare { escalated, cells: counted, share })
}

/// The escalation mutator (D3, rehomed by D5, renamed by D4) — what
/// `bee cells tier --tier ceiling` used to be, with the retired cost word
/// taken out of its spelling.
///
/// D4 (store `97ce5225`) makes `role` the cell's SOLE model selector, so the
/// three-value `tier` enum and the verb that wrote it retire. What does NOT
/// retire is this door: D5 keeps the 40 percent ration "unchanged in force",
/// and this function plus `bee cells escalate` is where it is enforced. The
/// old verb carried two jobs in one flag — pick a model tier, and escalate —
/// and only the second one was ever real (all 22 cells that carried
/// information in `tier` meant budget; 20 of them `ceiling`). So the tier
/// half is deleted and the escalation half keeps its name.
///
/// `escalate: true` sets the cell's escalation flag. When the post-assignment
/// escalated share would exceed `CEILING_SHARE_REFUSAL_MAX` it refuses,
/// naming the share and the threshold, unless `reason` is a non-blank
/// override — in which case the reason is recorded on the cell's trace as
/// `escalation_reason`. `escalate: false` is never budget-checked and DISARMS
/// the flag: `bee cells tier --tier generation` took a cell off the session
/// model before D5 and `bee cells escalate --off` still does. `reason` given
/// for an already-under-budget escalation is still persisted (harmless
/// metadata; never required there).
///
/// The literal `tier` string is no longer written. A stored record may still
/// carry one — D4 retires `tier` as a SELECTOR, it does not rewrite history —
/// and `cell_is_escalated` still reads that legacy spelling, which is what
/// keeps the ration firing on a store no one has run
/// `bee cells backfill-roles` against yet.
pub(crate) fn set_escalation(
    root: &Path,
    id: &str,
    escalate: bool,
    reason: Option<&str>,
) -> MR<Value> {
    let id2 = id.to_string();
    let reason2 = reason.map(str::to_string);
    mutate_cell(root, id, "escalateCell", Some("escalateCell"), false, move |cell_map| {
        if escalate {
            let feature = match cell_map.get("feature") {
                Some(Value::String(f)) if !f.is_empty() => Some(f.as_str()),
                _ => None,
            };
            let share = escalation_share_after(root, feature, &id2, true)?;
            let override_reason = reason2.as_deref().map(js_trim).filter(|r| !r.is_empty());
            if share.share > CEILING_SHARE_REFUSAL_MAX && override_reason.is_none() {
                return Err(Fail::Thrown(format!(
                    "escalateCell: cell \"{id2}\" refused — escalating it would put {}/{} of the feature's cells on the session model ({}%), over the {}% escalation budget (D3, decision 0012). Pass --reason <text> to override; the reason is recorded on the cell's trace as escalation_reason.",
                    share.escalated,
                    share.cells,
                    jsjson::js_f64_to_string(rsv::js_round(share.share * 100.0)),
                    jsjson::js_f64_to_string(rsv::js_round(CEILING_SHARE_REFUSAL_MAX * 100.0)),
                )));
            }
            if let Some(r) = override_reason {
                let mut trace = merge_trace(cell_map.get("trace"))?;
                trace.insert(ESCALATION_REASON_KEY.into(), Value::String(r.to_string()));
                cell_map.insert("trace".into(), Value::Object(trace));
            }
            cell_map.insert(ESCALATE_FIELD.into(), Value::Bool(true));
        } else if matches!(
            cell_map.get("tier"),
            Some(Value::String(t)) if t == crate::verbs::drivers::ESCALATION_WORD
        ) {
            // escalate-off-disarm D2: this cell carries the legacy
            // `tier: "ceiling"` spelling, which `cell_is_escalated` would
            // re-answer true the moment the key is gone — so the disarm is
            // recorded as an explicit false instead of a removal. The tier
            // string itself stays: D4 keeps stored history.
            cell_map.insert(ESCALATE_FIELD.into(), Value::Bool(false));
        } else {
            // Not an escalation, so the cell is not escalated. Removing the
            // key rather than writing `false` keeps absent meaning absent —
            // the same read every other optional cell field gets.
            cell_map.remove(ESCALATE_FIELD);
        }
        Ok(())
    })
}

pub(crate) fn escalate_off(flags: &rsv::Flags) -> Option<bool> {
    match flags.get("off") {
        Some(rsv::FlagV::S(s)) if s == "true" => Some(true),
        _ => bool_flag(flags, "off"),
    }
}

/// `bee cells escalate --id <id> [--reason <text>] [--off]` — the door
/// `bee cells tier --tier ceiling` used to be.
pub(crate) fn run_escalate(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(&flags, &["id", "reason", "off"]) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let off = escalate_off(&flags)?;
    // --reason <text> (D3): overrides the escalation-share budget refusal
    // below. A flag-alone `--reason` (no value) is unprovable here — same
    // as every other optional value-flag this verb group parses through
    // `opt_string_flag` — so it delegates to Node's validate().
    let reason = opt_string_flag(&flags, "reason")?;
    dispatch("cells escalate", use_json, t0, move |ctx| {
        let root = ctx.root.clone();
        let cell = set_escalation(&root, &id, !off, reason.as_deref())?;
        let text = format!(
            "Cell {} {}.",
            js_string_or_undefined(cell.get("id")),
            if off {
                "is no longer escalated — it runs on its role's model"
            } else {
                "escalated — it runs on the session model and charges the 40% ration"
            }
        );
        Ok(Out::Emit(cell, text, 0))
    })
}

// ── the mailbox hook at a cap (hm-2) ───────────────────────────────────────

fn commit_changed_lines(root: &Path, commit: &str) -> Option<u64> {
    let parent = format!("{commit}^");
    let out = crate::verbs::worktree::run_git(root, &["diff", "--numstat", &parent, commit]);
    if out.status != Some(0) {
        return None;
    }
    let mut total = 0u64;
    for row in out.stdout.unwrap_or_default().lines() {
        let mut cols = row.split('\t');
        let (added, removed) = (cols.next()?, cols.next()?);
        total += added.parse::<u64>().unwrap_or(0) + removed.parse::<u64>().unwrap_or(0);
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::verbs::test_inputs::tests::{git, repo, write};
    use serde_json::json;

    fn commit(root: &std::path::Path, cell: &str, path: &str) {
        write(root, path, cell);
        git(root, &["add", path]);
        git(root, &["commit", "-qm", &format!("work\n\ncell: {cell}")]);
    }

    fn cap(root: &std::path::Path, id: &str, listed: &str) -> Result<(), String> {
        let cell = json!({"id": id, "feature": "f", "title": "t", "lane": "tiny", "status": "claimed", "verify": "echo ok", "files": ["docs/read.md"], "affects_skills": [], "trace": {}});
        write(root, &format!(".bee/cells/{id}.json"), &cell.to_string());
        let report = json!({"outcome": "done", "tests": "echo ok — green:static — read", "deviations": []});
        let flags = CapFlags {
            id: id.to_string(),
            outcome: Some("done".to_string()),
            friction: None,
            files_changed: vec![json!(listed)],
            deviations: Vec::new(),
            deviation: None,
            override_reason: String::new(),
            session_flag: None,
            force_ownership: false,
            commit_pending: None,
            inline_reason: None,
            mistake: None,
            fix_at: None,
            no_mistakes: true,
            knowledge_used: None,
            no_knowledge_used: true,
            principle_used: None,
            no_principle_used: true,
            knowledge_wrong: None,
            report: Some(report.to_string()),
            sync_ack: None,
            from_job: None,
            proof_result: None,
            proof_reason: None,
        };
        match cap_cell_from_flags(root, &flags, false) {
            Ok(_) => Ok(()),
            Err(Fail::Thrown(text)) => Err(text),
            Err(_) => panic!("delegated"),
        }
    }

    #[test]
    fn cap_sync_door_reads_the_own_commit_of_the_cell() {
        let dir = repo(&[("a.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        commit(root, "c-1", "a.rs");
        commit(root, "c-2", "skills/two/SKILL.md");
        assert_eq!(cap(root, "c-1", "a.rs"), Ok(()));

        commit(root, "c-3", "skills/three/SKILL.md");
        commit(root, "c-4", "b.rs");
        let refused = cap(root, "c-3", "a.rs").unwrap_err();
        assert!(refused.contains("skills/three/SKILL.md"), "{refused}");

        commit(root, "c-2", "skills/two/more.md");
        assert_eq!(cap(root, "c-5", "a.rs"), Ok(()));
        let refused = cap(root, "c-6", "skills/two/more.md").unwrap_err();
        assert!(refused.contains("skills/two/more.md"), "{refused}");
    }
}
