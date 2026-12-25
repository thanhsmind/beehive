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
    let report_value: Value = match &f.report {
        Some(raw) => parse_report_flag(raw, cell_verify)?,
        None => {
            return Err(Fail::Thrown(format!(
                "capCell: cell \"{id}\" refused — --report is required: a JSON object with keys {} (tests as a D8 proof string \"<command> — <result> — <scope reason>\", e.g. \"cargo test -p bee — green:unit — touched close.rs\"). FIX: pass --report '<json>' or --report-file <path> with outcome, files, and tests.",
                REPORT_KEYS.join(", ")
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
                "capCell: cell \"{id}\" refused — --report key \"tests\" must be a proof string \"<command> — <result> — <scope reason>\". FIX: use result green:unit, green:static, green:live, or green:red-first."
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
            && !proof_meets_floor(floor, &proof_result) {
                problems.push(format!(
                    "capCell: cell \"{id}\" refused — its proof result \"{proof_result}\" is weaker than this cell's floor {floor}. Re-run the proof so it shows {floor}, or say why in a deviation and ask the leader."
                ));
            }
        if principles_used_answer == PrinciplesUsedAnswer::Silent && prepare_put_in_principles_arm(root, id) {
            problems.push(format!(
                "capCell: cell \"{id}\" refused — its prepare record put it in the principles arm, so the cap must answer which principle changed a decision: pass --principle-used \"<slug> — <the decision it changed>\", or --no-principle-used (a report may carry a principles_used array, [] for none)."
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
                "capCell: cell \"{id}\" refused — an inline cap (--inline-reason) is not allowed on a code-touching cell: the worker that writes the code and the tester that verifies it are separate dispatched workers. FIX: dispatch the cell with `bee dispatch prepare --claim`, then cap it from that worker."
            )));
        }
        let lane = match cell_map.get("lane") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        if lane == "small" || lane == "standard" || lane == "high-risk" {
            if f.files_changed.is_empty() {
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
            if !commit.is_empty() && commit != "none"
                && let Some(pid) = crate::verbs::worktree::commit_patch_id(root, commit)
                    && let Value::Object(map) = &mut stored_report {
                        map.insert("patch_id".into(), Value::String(pid));
                    }
            if let Some(lines) = commit_changed_lines(root, commit) {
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
            if let Some(rows) = head_commit_numstat(&history_root) {
                for row in rows {
                    let norm = normalize_cell_path(&row.path);
                    if !norm.is_empty() && !touched_set.contains(&norm) {
                        touched_set.push(norm);
                    }
                }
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

pub(crate) fn prepare_put_in_principles_arm(root: &Path, id: &str) -> bool {
    let path = root.join(".bee").join("logs").join("dispatch.jsonl");
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v.get("cell").and_then(Value::as_str) == Some(id))
        .filter_map(|v| v.get("principles_arm").and_then(Value::as_str).map(str::to_string))
        .next_back()
        .is_some_and(|arm| matches!(arm.as_str(), "full" | "summary" | "principles"))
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
        // "none" is the Result form's own word for "no commit", not a sha.
        commit: report_line("commit").filter(|c| c != "none"),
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

        let git_facts = read_job_git_facts(job_cwd, root);

        let cell_opt = read_cell_norm(root, &cap_flags.id)?;
        let cell_val = cell_opt.ok_or_else(|| {
            Fail::Thrown(format!("capCell: cell \"{}\" not found.", cap_flags.id))
        })?;
        let cell_verify = cell_val.get("verify").and_then(Value::as_str).unwrap_or("").trim();

        let report_json = report_from_job(
            &job_val,
            &mailbox_result,
            git_facts,
            cell_verify,
            proof_result,
            cap_flags.proof_reason.as_deref(),
        )
        .map_err(Fail::Thrown)?;

        files_source = Some(if mailbox_result.files_changed.is_empty() {
            "git fallback"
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
    let cell = cap_cell_from_flags(root, &cap_flags, true)?;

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
    lines.push(match (&release_failure, released.len()) {
        (Some((error, fix)), _) => {
            format!("Cap stands, but releasing reservations FAILED ({error}) — run: {fix}")
        }
        (None, 0) => "No active reservations to release.".to_string(),
        (None, n) => format!("Released {n} reservation(s): {}.", released.join(", ")),
    });
    lines.push("next: reply [DONE] with the one-line outcome, files touched, and the commit hash.".to_string());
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

#[cfg(test)]
mod tests {
    use super::*;

    const PROOF: &str = "cargo test -p bee — green:unit — the cap hook only";

    fn mailbox_cell(root: &Path, id: &str) {
        let dir = root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        let body = json!({
            "id": id, "feature": "human-mailbox", "title": "the store that holds a letter",
            "action": "a", "verify": "cargo test -p bee", "lane": "tiny", "status": "claimed",
            "deps": [], "files": [], "trace": {},
        });
        std::fs::write(dir.join(format!("{id}.json")), jsjson::stringify_pretty(&body)).unwrap();
    }

    fn mailbox_cap_flags(id: &str, outcome: &str) -> CapFlags {
        CapFlags {
            id: id.to_string(),
            outcome: Some(outcome.to_string()),
            friction: None,
            files_changed: vec![json!("packages/bee-rs/crates/bee/src/verbs/mailbox.rs")],
            deviations: Vec::new(),
            deviation: None,
            override_reason: String::new(),
            mistake: None,
            fix_at: None,
            no_mistakes: false,
            knowledge_used: None,
            knowledge_wrong: None,
            no_knowledge_used: false,
            principle_used: None,
            no_principle_used: false,
            // Pinned so the run this test reads back can never depend on a
            // BEE_SESSION_ID/CLAUDE_CODE_SESSION_ID the test process inherited.
            session_flag: Some("mb-run".to_string()),
            force_ownership: false,
            commit_pending: None,
            inline_reason: None,
            report: Some(
                json!({
                    "outcome": "o",
                    "commit": "abc1234",
                    "files": [],
                    "tests": PROOF,
                    "deviations": [
                        "a free-form line with no three parts",
                        {
                            "what": "Recorded the sentence at the stop",
                            "why": "The composing pass may not author",
                            "kind": "found a better route",
                        },
                    ],
                })
                .to_string(),
            ),
            sync_ack: None,
            from_job: None,
            proof_result: None,
            proof_reason: None,
        }
    }

    #[test]
    fn a_cap_appends_its_mailbox_entry_the_moment_it_lands() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();

        // D9: this checkout is not armed — no herding block, no owner
        // switch — and it still records everything.
        assert!(!crate::verbs::mailbox::armed(root));

        mailbox_cell(root, "mb-1");
        let capped =
            cap_cell_from_flags(root, &mailbox_cap_flags("mb-1", "Taught bee to write a note"), false)
                .unwrap();
        assert_eq!(capped["status"], json!("capped"));

        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 1, "the cap appended exactly one entry");
        let entry = &entries[0];
        assert_eq!(entry.kind, "cap");
        // D8: the sentence, written at the moment, is the human line the cap
        // already carried.
        assert_eq!(entry.what, "Taught bee to write a note");
        assert_eq!(entry.files, vec!["packages/bee-rs/crates/bee/src/verbs/mailbox.rs".to_string()]);
        assert_eq!(entry.commit.as_deref(), Some("abc1234"));
        assert_eq!(entry.proof.as_deref(), Some(PROOF));
        let departure = entry.departure.as_ref().expect("the three-part report deviation is read");
        assert_eq!(departure.kind, "found a better route");
        assert!(!entry.at.is_empty(), "the moment is recorded");

        // A second stop in the same run appends beside the first, in order —
        // one file per run, never one letter per stop (D11).
        mailbox_cell(root, "mb-2");
        cap_cell_from_flags(root, &mailbox_cap_flags("mb-2", "Wired the second stop"), false)
            .unwrap();
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].what, "Wired the second stop");
    }

    fn pane_usage_line(model: &str, req: &str, input: u32, output: u32, cw: u32, cr: u32) -> String {
        format!(
            r#"{{"type":"assistant","sessionId":"sess-{req}","requestId":"{req}","timestamp":"2026-08-30T12:00:00.000Z","message":{{"model":"{model}","usage":{{"input_tokens":{input},"output_tokens":{output},"cache_creation_input_tokens":{cw},"cache_read_input_tokens":{cr}}}}}}}"#
        )
    }

    fn herding_job_for(root: &Path, job: &str, cell: &str, transcript: Option<&str>) {
        let dir = root.join(".bee").join("mailbox").join(job);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("job.json"), json!({"job_id": job, "cell_id": cell}).to_string()).unwrap();
        if let Some(body) = transcript {
            let path = root.join(format!("{job}.jsonl"));
            std::fs::write(&path, format!("{body}\n")).unwrap();
            std::fs::write(dir.join("activity.json"), json!({"transcript_path": path}).to_string()).unwrap();
        }
    }

    #[test]
    fn a_capped_cell_carries_its_herding_workers_tokens_per_model() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();
        mailbox_cell(root, "u-1");
        mailbox_cell(root, "u-2");
        herding_job_for(root, "job-a", "u-1", Some(&pane_usage_line("sonnet", "p1", 1000, 100, 0, 5000)));
        herding_job_for(root, "job-b", "u-2", Some(&pane_usage_line("sonnet", "p2", 7, 7, 7, 7)));

        let capped = cap_cell_from_flags(root, &mailbox_cap_flags("u-1", "Landed"), false).unwrap();
        assert!(capped.get("usage_reason").is_none());
        assert_eq!(capped["usage"]["total"].as_f64(), Some(6100.0));
        assert_eq!(capped["usage"]["new"].as_f64(), Some(1100.0));
        assert_eq!(capped["usage"]["cached"].as_f64(), Some(5000.0));
        assert_eq!(capped["usage"]["models"]["sonnet"]["total"].as_f64(), Some(6100.0));
        assert_eq!(capped["usage"]["jobs"], json!(["job-a"]));
    }

    #[test]
    fn a_capped_cell_with_no_attributable_session_records_null_and_a_reason() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();
        mailbox_cell(root, "n-1");
        mailbox_cell(root, "n-2");
        herding_job_for(root, "job-x", "n-2", None);

        let none = cap_cell_from_flags(root, &mailbox_cap_flags("n-1", "Landed"), false).unwrap();
        assert_eq!(none["usage"], Value::Null);
        assert!(none["usage_reason"].as_str().unwrap().contains("no herding job"));

        let unreadable = cap_cell_from_flags(root, &mailbox_cap_flags("n-2", "Landed"), false).unwrap();
        assert_eq!(unreadable["usage"], Value::Null);
        assert!(unreadable["usage_reason"].as_str().unwrap().contains("no readable session transcript"));
    }

    // ── reflection-becomes-lesson D5: the cap collects the answer ────────

    /// A cap whose report carries `mistakes`, with `<mistakes>` spliced into
    /// the report JSON. Everything else is `mailbox_cap_flags`' own shape.
    fn cap_flags_with_mistakes(id: &str, mistakes: &str) -> CapFlags {
        let mut flags = mailbox_cap_flags(id, "Landed the work");
        flags.report = Some(format!(
            "{{\"outcome\":\"o\",\"commit\":\"abc1234\",\"files\":[],\"tests\":\"{PROOF}\",\"deviations\":[\"followed the plan\"],\"mistakes\":{mistakes}}}"
        ));
        flags
    }

    /// TRUTH: the cap is the ONE writer and it fills BOTH sinks from ONE
    /// reading — the cell's own trace and the run's mailbox — so the two can
    /// never disagree about what this cell hit.
    #[test]
    fn a_cap_that_reports_mistakes_fills_both_sinks_from_one_reading() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m1");
        let capped = cap_cell_from_flags(
            root,
            &cap_flags_with_mistakes(
                "mb-m1",
                "[\"Guessed the folder name — Read the path back first — architecture\"]",
            ),
            false,
        )
        .unwrap();

        // SINK ONE: the cell's own trace, in the three parts the door read.
        assert_eq!(
            capped["trace"]["mistakes"],
            json!([{
                "wrong": "Guessed the folder name",
                "better": "Read the path back first",
                "fix_at": "architecture",
            }])
        );
        assert!(capped["trace"].get("no_mistakes").is_none(), "a mistake is not a clean run");

        // SINK TWO: the run's mailbox, where the letter reads it.
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 2, "the cap stop, then the mistake");
        assert_eq!(entries[0].kind, crate::verbs::mailbox::KIND_CAP);
        assert!(entries[1].is_reflection());
        assert_eq!(entries[1].what, "Guessed the folder name");
        assert_eq!(entries[1].better.as_deref(), Some("Read the path back first"));
        assert_eq!(entries[1].fix_at.as_deref(), Some("architecture"));
    }

    /// TRUTH (mistake-fix-at D1): the OBJECT shape of a report item carries
    /// the layer under its own key, and it lands in both sinks exactly as the
    /// one-line shape does — two spellings, one record.
    #[test]
    fn a_report_mistake_object_carries_the_layer_under_its_own_key() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m6");
        let capped = cap_cell_from_flags(
            root,
            &cap_flags_with_mistakes(
                "mb-m6",
                "[{\"wrong\":\"Guessed the folder name\",\"better\":\"Read it first\",\"fix_at\":\"architecture\"}]",
            ),
            false,
        )
        .unwrap();
        assert_eq!(capped["trace"]["mistakes"][0]["fix_at"], json!("architecture"));
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries[1].fix_at.as_deref(), Some("architecture"));
    }

    /// TRUTH (mistake-fix-at D1): `--mistake` and `--fix-at` are ONE record,
    /// read through the same door — the flag pair lands the layer in both
    /// sinks, and the trace object spells it as its third key.
    #[test]
    fn the_cap_flag_pair_records_the_layer_in_both_sinks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m7");
        let mut flags = mailbox_cap_flags("mb-m7", "Landed the work");
        flags.mistake = Some("Guessed the folder name — Read the path back first".to_string());
        flags.fix_at = Some("check".to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();

        assert_eq!(
            capped["trace"]["mistakes"],
            json!([{
                "wrong": "Guessed the folder name",
                "better": "Read the path back first",
                "fix_at": "check",
            }])
        );
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert!(entries[1].is_reflection());
        assert_eq!(entries[1].fix_at.as_deref(), Some("check"));
    }

    /// TRUTH: a cap that was ASKED and hit none says so — in both sinks — and
    /// that stored answer is what keeps silence and a clean run apart.
    #[test]
    fn a_cap_that_reports_an_empty_mistakes_array_states_the_clean_run() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m2");
        let capped =
            cap_cell_from_flags(root, &cap_flags_with_mistakes("mb-m2", "[]"), false).unwrap();

        assert_eq!(capped["trace"]["no_mistakes"], json!(true));
        assert!(capped["trace"].get("mistakes").is_none());
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 2);
        assert!(entries[1].is_no_mistakes());
        assert!(entries[1].is_mistakes_answer());
    }

    /// TRUTH: the `--no-mistakes` FLAG says the same thing as an empty array —
    /// one answer, one recorded shape, whichever door the caller came through.
    #[test]
    fn the_clean_run_flag_records_the_same_answer_as_an_empty_array() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m3");
        let mut flags = mailbox_cap_flags("mb-m3", "Landed the work");
        flags.no_mistakes = true;
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(capped["trace"]["no_mistakes"], json!(true));
        assert!(crate::verbs::mailbox::read_entries(root, "mb-run")[1].is_no_mistakes());
    }

    /// TRUTH: SILENCE IS NOT AN ANSWER. A cap that says nothing about
    /// mistakes records nothing — no trace key, no mailbox entry — which is
    /// exactly what `bee close` refuses on. Writing a "clean" here would be
    /// the silence D1 exists to end, spelled as an answer.
    #[test]
    fn a_cap_that_says_nothing_about_mistakes_records_no_answer_at_all() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m4");
        // The pre-existing fixture: a report with no `mistakes` key, and no
        // flag — byte-identical to every cap that shipped before this
        // feature.
        let capped =
            cap_cell_from_flags(root, &mailbox_cap_flags("mb-m4", "Landed the work"), false)
                .unwrap();
        assert!(capped["trace"].get("mistakes").is_none());
        assert!(capped["trace"].get("no_mistakes").is_none());
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 1, "the cap stop, and nothing else");
    }

    /// TRUTH: half a mistake is refused by the SAME three-part door
    /// `bee mailbox reflect` uses, and the refusal names the missing part.
    /// It refuses nothing that worked before: `--mistake` did not exist.
    #[test]
    fn a_half_written_mistake_is_refused_by_the_two_part_door() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m5");
        let mut flags = mailbox_cap_flags("mb-m5", "Landed the work");
        flags.mistake = Some("Guessed the folder name".to_string());
        flags.fix_at = Some("check".to_string());
        let err = match cap_cell_from_flags(root, &flags, false) {
            Err(Fail::Thrown(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert!(err.contains("--better"), "{err}");
        assert!(err.contains("mb-m5"), "the refusal names the cell: {err}");
        // Refused BEFORE any write: the cell is untouched and the run
        // recorded no stop.
        assert!(!crate::verbs::mailbox::entries_dir(root).exists());
    }

    /// TRUTH (mistake-fix-at D1): a `--mistake` with no `--fix-at` is refused
    /// BY NAME, at the same door, before any write. The layer is the third
    /// required part of the record, never a field the cap fills in for the
    /// worker — an empty layer is the silence D1 exists to end.
    #[test]
    fn a_cap_mistake_without_a_layer_is_refused_naming_the_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m8");
        let mut flags = mailbox_cap_flags("mb-m8", "Landed the work");
        flags.mistake = Some("Guessed the folder name — Read the path back first".to_string());
        let err = match cap_cell_from_flags(root, &flags, false) {
            Err(Fail::Thrown(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert!(err.contains("--fix-at"), "{err}");
        for layer in crate::verbs::mailbox::FIX_AT_VALUES {
            assert!(err.contains(layer), "the refusal does not list {layer}: {err}");
        }
        assert!(err.contains("mb-m8"), "the refusal names the cell: {err}");
        assert!(!crate::verbs::mailbox::entries_dir(root).exists());
    }

    /// TRUTH (mistake-fix-at D1): a report item written in the OLD two-part
    /// shape is refused naming the third part — the door is one, so a worker
    /// on an old habit gets the same words at the cap it would get at
    /// `bee mailbox reflect`.
    #[test]
    fn a_two_part_report_mistake_is_refused_naming_the_third_part() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-m9");
        let err = match cap_cell_from_flags(
            root,
            &cap_flags_with_mistakes(
                "mb-m9",
                "[\"Guessed the folder name — Read the path back first\"]",
            ),
            false,
        ) {
            Err(Fail::Thrown(why)) => why,
            other => panic!("expected a refusal, got {other:?}"),
        };
        assert!(err.contains("--fix-at"), "{err}");
        assert!(err.contains("mb-m9"), "the refusal names the cell: {err}");
        assert!(!crate::verbs::mailbox::entries_dir(root).exists());
    }

    #[test]
    fn a_cap_whose_mailbox_cannot_be_written_still_caps() {
        // D10: a cap in a run that files no letter behaves exactly as it did
        // before this feature. `entries` occupied by a plain file makes every
        // append fail; the cap must land anyway.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(crate::verbs::mailbox::mailbox_dir(root)).unwrap();
        std::fs::write(crate::verbs::mailbox::entries_dir(root), "not a directory").unwrap();

        mailbox_cell(root, "mb-3");
        let capped =
            cap_cell_from_flags(root, &mailbox_cap_flags("mb-3", "Landed anyway"), false).unwrap();
        assert_eq!(capped["status"], json!("capped"));
        assert!(crate::verbs::mailbox::read_entries(root, "mb-run").is_empty());
    }

    #[test]
    fn a_cap_with_no_outcome_falls_back_to_the_title_in_the_mailbox() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-4");
        let mut flags = mailbox_cap_flags("mb-4", "");
        flags.outcome = None;
        cap_cell_from_flags(root, &flags, false).unwrap();
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries[0].what, "Finished the store that holds a letter.");
    }

    // ── D4/D13 + slp D2(e): the blocker stop, the first producer of an
    //    item for the letter's `Needs your call` section ──────────────────

    const BLOCK_REASON: &str = "Which name do you want for the folder?";

    #[test]
    fn a_block_files_the_item_the_needs_your_call_section_never_had() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();
        // D9: unarmed, and it still records — arming decides only whether a
        // letter is composed at the end of the run.
        assert!(!crate::verbs::mailbox::armed(root));
        mailbox_cell(root, "mb-5");

        let blocked = block_cell(root, "mb-5", BLOCK_REASON, Some("mb-run"), false).unwrap();
        assert_eq!(blocked["status"], json!("blocked"));
        assert_eq!(blocked["trace"]["blocked_reason"], json!(BLOCK_REASON));

        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert_eq!(entries.len(), 1, "the block appended exactly one entry");
        let entry = &entries[0];
        assert_eq!(entry.kind, crate::verbs::mailbox::KIND_BLOCKER);
        // D8: the reason it just stored IS the sentence, verbatim — never
        // re-worded, and never composed out of the cell's title.
        assert_eq!(entry.what, BLOCK_REASON);
        assert!(!entry.at.is_empty(), "the moment is recorded");
        // D13: the blocked cell and the recorded reason, and nothing else.
        assert_eq!(entry.needs_you.len(), 1);
        let item = &entry.needs_you[0];
        assert_eq!(item.id, "mb-5");
        assert_eq!(item.what, BLOCK_REASON);
        assert_eq!(item.blocks, "the store that holds a letter");

        // The section every letter so far has dropped now has something to
        // report, and the blocker's own sentence lands under D7's
        // "Broken or unfinished" rather than under "Done".
        let body = crate::verbs::mailbox::compose_body(&entries);
        assert!(body.contains("## Needs your call"), "body was:\n{body}");
        assert!(
            body.contains(
                "- [mb-5] Which name do you want for the folder? — blocks: the store that holds a letter"
            ),
            "body was:\n{body}"
        );
        let broken_at = body.find("## Broken or unfinished").unwrap();
        assert!(body.find(&format!("- {BLOCK_REASON}")).unwrap() > broken_at, "body was:\n{body}");
    }

    #[test]
    fn a_block_whose_mailbox_cannot_be_written_is_still_a_recorded_block() {
        // D10: the block is the operation, the letter is the notification. A
        // letter that cannot be written must never turn a recorded block into
        // a different error.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(crate::verbs::mailbox::mailbox_dir(root)).unwrap();
        std::fs::write(crate::verbs::mailbox::entries_dir(root), "not a directory").unwrap();

        mailbox_cell(root, "mb-6");
        let blocked =
            block_cell(root, "mb-6", "The two doors disagree", Some("mb-run"), false).unwrap();
        assert_eq!(blocked["status"], json!("blocked"));
        assert_eq!(blocked["trace"]["blocked_reason"], json!("The two doors disagree"));
        assert!(crate::verbs::mailbox::read_entries(root, "mb-run").is_empty());
    }

    #[test]
    fn a_cap_still_asks_the_human_for_nothing() {
        // The other half of the same rule: a cap records finished work, so
        // its entry carries no item and its letter drops the section.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        mailbox_cell(root, "mb-7");
        cap_cell_from_flags(root, &mailbox_cap_flags("mb-7", "Did the work"), false).unwrap();
        let entries = crate::verbs::mailbox::read_entries(root, "mb-run");
        assert!(entries[0].needs_you.is_empty());
        assert!(!crate::verbs::mailbox::compose_body(&entries).contains("## Needs your call"));
    }

    // ── D5 + D10: the departure contract, enforced only while armed ─────

    const DEPARTURE: &str =
        "Split the store in two — one file per run survives a run that dies — found a better route";

    /// Both arming signals (hm-2): the config's herding block says this
    /// checkout CAN run unattended, the owner's marker says this run IS.
    fn arm_the_mailbox(root: &Path) {
        std::fs::create_dir_all(root.join(".bee").join("tmp")).unwrap();
        std::fs::write(
            root.join(".bee").join("config.json"),
            r#"{"herding": {"agent_command": "claude-sonnet"}}"#,
        )
        .unwrap();
        std::fs::write(root.join(".bee").join("tmp").join("bee-herding.enable"), "").unwrap();
        assert!(mailbox::armed(root), "both arming signals are set");
    }

    /// The same cap flags as above, but with an EMPTY report deviations
    /// array — the state a cell that recorded nothing arrives in.
    fn quiet_cap_flags(id: &str) -> CapFlags {
        let mut flags = mailbox_cap_flags(id, "Did the work");
        flags.report = Some(
            json!({"outcome": "o", "commit": "abc1234", "files": [], "tests": PROOF, "deviations": []})
                .to_string(),
        );
        flags
    }

    fn trace_deviations(capped: &Value) -> Vec<String> {
        capped["trace"]["deviations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| jsjson::js_to_string(d))
            .collect()
    }

    #[test]
    fn the_four_combinations_of_arming_and_a_departure_all_read_correctly() {
        // plan.md's demo for this phase: one cap WITH a departure and one
        // WITHOUT, in both an armed and an unarmed run.

        // 1. ARMED + a departure — stated in D5's three parts, kept as the
        //    line it was, and read into the letter's own departure field.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        arm_the_mailbox(root);
        mailbox_cell(root, "dep-1");
        let mut flags = quiet_cap_flags("dep-1");
        flags.deviation = Some(DEPARTURE.to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(capped["status"], json!("capped"));
        assert_eq!(trace_deviations(&capped), vec![DEPARTURE.to_string()]);
        assert_eq!(capped["trace"].get("plan_followed"), None, "a departure is not a no-departure");
        let entry = &crate::verbs::mailbox::read_entries(root, "mb-run")[0];
        let departure = entry.departure.as_ref().expect("the three parts reach the letter");
        assert_eq!(departure.what, "Split the store in two");
        assert_eq!(departure.why, "one file per run survives a run that dies");
        assert_eq!(departure.kind, "found a better route");

        // 2. ARMED + no departure — the cell SAYS the plan was followed. The
        //    statement is not a deviation (it would teach the miner a
        //    pattern out of silence), so it is recorded as its own fact.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        arm_the_mailbox(root);
        mailbox_cell(root, "dep-2");
        let mut flags = quiet_cap_flags("dep-2");
        flags.deviation = Some("Followed the plan.".to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(capped["status"], json!("capped"));
        assert!(trace_deviations(&capped).is_empty(), "a no-departure is not a deviation");
        assert_eq!(capped["trace"]["plan_followed"], json!(true));
        assert!(
            crate::verbs::mailbox::read_entries(root, "mb-run")[0].departure.is_none(),
            "nothing to report renders as nothing, never as an empty departure"
        );

        // The worker's own report may carry the statement instead of the
        // flag — same reading, same record.
        mailbox_cell(root, "dep-3");
        let mut flags = quiet_cap_flags("dep-3");
        flags.report = Some(
            json!({"outcome": "o", "commit": "abc1234", "files": [], "tests": PROOF,
                   "deviations": ["followed the plan"]})
            .to_string(),
        );
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert!(trace_deviations(&capped).is_empty());
        assert_eq!(capped["trace"]["plan_followed"], json!(true));

        // 3. UNARMED + a departure — nothing about the flag changes, and the
        //    entry layer still reads the three parts (D9: every session
        //    records its span, armed or not).
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();
        assert!(!mailbox::armed(root));
        mailbox_cell(root, "dep-4");
        let mut flags = quiet_cap_flags("dep-4");
        flags.deviation = Some(DEPARTURE.to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(trace_deviations(&capped), vec![DEPARTURE.to_string()]);
        assert!(crate::verbs::mailbox::read_entries(root, "mb-run")[0].departure.is_some());

        // 4. UNARMED + nothing said at all — the byte-identical flagless
        //    behaviour dc6a2d26 promised, which is exactly what D10 bounds
        //    the new rule to protect.
        mailbox_cell(root, "dep-5");
        let capped = cap_cell_from_flags(root, &quiet_cap_flags("dep-5"), false).unwrap();
        assert_eq!(capped["status"], json!("capped"));
        assert!(trace_deviations(&capped).is_empty());
        assert_eq!(capped["trace"].get("plan_followed"), None);
    }

    #[test]
    fn an_armed_cap_that_says_nothing_is_refused_and_writes_nothing() {
        // D5's teeth: an empty field cannot be told apart from a worker who
        // never looked, so the armed cap must state one or the other.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        arm_the_mailbox(root);
        mailbox_cell(root, "dep-6");
        let err = cap_cell_from_flags(root, &quiet_cap_flags("dep-6"), false).unwrap_err();
        let Fail::Thrown(refusal) = err else { panic!("expected a named refusal") };
        assert!(refusal.contains("--deviation"), "{refusal}");
        assert!(refusal.contains("followed the plan"), "{refusal}");
        assert!(refusal.contains("found a better route"), "the four kinds are named: {refusal}");

        // Nothing was written: the cell stays exactly as it was claimed, and
        // no entry reached the mailbox.
        let cell = read_cell_norm(root, "dep-6").unwrap().unwrap();
        assert_eq!(cell["status"], json!("claimed"));
        assert!(crate::verbs::mailbox::read_entries(root, "mb-run").is_empty());
    }

    #[test]
    fn an_armed_cap_refuses_a_free_form_line_and_a_kind_outside_the_four() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        arm_the_mailbox(root);

        // The free-form one-line value dc6a2d26 accepted is what D5 narrows.
        mailbox_cell(root, "dep-7");
        let mut flags = quiet_cap_flags("dep-7");
        flags.deviation = Some("worked around a thing".to_string());
        let Fail::Thrown(refusal) = cap_cell_from_flags(root, &flags, false).unwrap_err() else {
            panic!("expected a named refusal")
        };
        assert!(refusal.contains("three parts"), "{refusal}");
        assert!(refusal.contains("hit an unforeseen obstacle"), "{refusal}");

        // A worker's structured deviation with a kind nobody agreed on.
        mailbox_cell(root, "dep-8");
        let mut flags = quiet_cap_flags("dep-8");
        flags.report = Some(
            json!({"outcome": "o", "commit": "abc1234", "files": [], "tests": PROOF,
                   "deviations": [{"what": "did x", "why": "y", "kind": "felt like it"}]})
            .to_string(),
        );
        let Fail::Thrown(refusal) = cap_cell_from_flags(root, &flags, false).unwrap_err() else {
            panic!("expected a named refusal")
        };
        assert!(refusal.contains("felt like it"), "{refusal}");

        // A departure attempt missing one of the three parts.
        mailbox_cell(root, "dep-9");
        let mut flags = quiet_cap_flags("dep-9");
        flags.report = Some(
            json!({"outcome": "o", "commit": "abc1234", "files": [], "tests": PROOF,
                   "deviations": [{"what": "did x", "kind": "found a better route"}]})
            .to_string(),
        );
        let Fail::Thrown(refusal) = cap_cell_from_flags(root, &flags, false).unwrap_err() else {
            panic!("expected a named refusal")
        };
        assert!(refusal.contains("why"), "{refusal}");

        // A free-form NOTE beside a real departure is still fine: D5
        // narrowed what a departure IS, never what may be written down.
        mailbox_cell(root, "dep-10");
        let mut flags = quiet_cap_flags("dep-10");
        flags.report = Some(
            json!({"outcome": "o", "commit": "abc1234", "files": [], "tests": PROOF,
                   "deviations": ["a note about the day", DEPARTURE]})
            .to_string(),
        );
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(capped["status"], json!("capped"));
        assert_eq!(
            trace_deviations(&capped),
            vec!["a note about the day".to_string(), DEPARTURE.to_string()]
        );
    }

    #[test]
    fn an_unarmed_cap_keeps_the_free_form_line_dc6a2d26_promised() {
        // D10 in one test: the same value the armed run refuses is recorded
        // unchanged when no letter will be filed.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{}").unwrap();
        mailbox_cell(root, "dep-11");
        let mut flags = quiet_cap_flags("dep-11");
        flags.deviation = Some("worked around a thing".to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(trace_deviations(&capped), vec!["worked around a thing".to_string()]);
        // Even the plan-followed statement is left where it was written: an
        // unarmed cap is not asked for it, so nothing lifts it out.
        mailbox_cell(root, "dep-12");
        let mut flags = quiet_cap_flags("dep-12");
        flags.deviation = Some("followed the plan".to_string());
        let capped = cap_cell_from_flags(root, &flags, false).unwrap();
        assert_eq!(trace_deviations(&capped), vec!["followed the plan".to_string()]);
        assert_eq!(capped["trace"].get("plan_followed"), None);
    }
}

#[cfg(test)]
mod escalate_v2_off_tests {
    use super::*;

    fn off_of(tokens: &[&str]) -> Option<bool> {
        let (flags, _) = rsv::parse_flags(tokens)?;
        escalate_off(&flags)
    }

    #[test]
    fn escalate_v2_bare_off_parses_as_true() {
        assert_eq!(off_of(&["--id", "c-1", "--off"]), Some(true));
        assert_eq!(off_of(&["--off", "--id", "c-1"]), Some(true));
    }

    #[test]
    fn escalate_v2_off_equals_true_clears_and_false_escalates() {
        assert_eq!(off_of(&["--id", "c-1", "--off=true"]), Some(true));
        assert_eq!(off_of(&["--id", "c-1", "--off=false"]), Some(false));
        assert_eq!(off_of(&["--id", "c-1"]), Some(false));
    }

    #[test]
    fn escalate_v2_off_clears_an_escalated_cell_without_the_budget_check() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..4 {
            let cell = json!({
                "id": format!("c-{i}"), "feature": "f", "title": "t", "action": "a", "verify": "v",
                "lane": "standard", "role": "code", "status": "open", "deps": [], "files": [],
                "escalate": true, "trace": {},
            });
            std::fs::write(dir.join(format!("c-{i}.json")), jsjson::stringify_pretty(&cell)).unwrap();
        }
        let cleared = set_escalation(root, "c-0", false, None).unwrap();
        assert!(cleared.get(ESCALATE_FIELD).is_none(), "{cleared}");
        assert!(!crate::verbs::cells::cell_is_escalated(&cleared));
    }
}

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
