// the test runner, the reservations-release half of finish, and the delegation pre-scans
//
// Split out of the single 9.4k-line verbs/cells.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{self, read_json, write_json_atomic, ReadJson};
use crate::jsjson;
use crate::lock;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root, Roots, StoreRoots};
use crate::state as bstate;
use crate::verbs::reservations as rsv;
use crate::verbs::reviews::session_covers_candidate;
use crate::verbs::reservations::{Err2, FlagV, Out, R2};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use serde_json::{json, Map, Number, Value};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ─── test runner (lib/test-runner.mjs) ─────────────────────────────────────

pub(crate) const TEST_RESULTS_RELATIVE: &str = ".bee/logs/test-results.json";

pub(crate) fn test_results_path(root: &Path) -> PathBuf {
    root.join(".bee").join("logs").join("test-results.json")
}

// decision 13ce1858 (test-cadence-boundary D1): the cap's own copy of the
// declared-test runner (spawn_declared/run_declared_tests/CmdRun/TestsRun/
// tests_record_value/first_failure_line, plus this file's own posix_shell)
// is DELETED here — `cap_cell_from_flags` no longer runs any test command,
// so nothing in this crate called this copy anymore. Decisions 58ec9664 and
// 1f534837 later retired the doors' own copies too — `bee close` and
// `bee worktree merge` now call `crate::verbs::cells::feature_proof_check`
// (drivers/close.rs, worktree/phases.rs) and check the cap's recorded proof
// line instead of running the command themselves; no local door runs a test
// process any more, only CI does, on every push. `TEST_RESULTS_RELATIVE`/
// `test_results_path` above stay: other doors
// (the D2 red-base claim check, `cells finish --report`'s trace, the
// verify-none check) still read the last recorded record.

// ─── wfl-1 (docs/history/workflow-lessons/plan.md) — the structured worker
// Result form ─────────────────────────────────────────────────────────────
// `bee cells finish --report <json-string>` — the machine-readable
// counterpart to worker-cell.md's Result-form block, so tending reads the
// form instead of parsing prose. Exactly REPORT_KEYS, each required; an
// unknown key or a missing one is refused by name (frd-1's own "name the
// flag" posture). Absent `--report` never touches `trace.report` at all —
// old finish behavior stays byte-identical.

/// The Result form's five REQUIRED keys, in the order worker-cell.md
/// documents them.
pub(crate) const REPORT_KEYS: [&str; 5] = ["outcome", "commit", "files", "tests", "deviations"];

/// reflection-becomes-lesson: the Result form's optional keys — accepted,
/// never demanded.
///
/// `mistakes` is the worker's answer to "did anything go wrong": an array,
/// each entry one mistake in two parts. It is OPTIONAL here on purpose. Every
/// caller that shipped before it exists keeps working byte for byte, and the
/// cap adds no refusal of its own — the door that demands the answer is
/// `bee close`, which reads the capped cells and names the ones that never
/// answered. Making the key required here would refuse caps mid-flight for a
/// field their prompt never mentioned.
///
/// `baseline` (proof-honesty D4, decision f4261145): what the same proof
/// command produced on the base commit before this change — the floor a
/// result is read against. Optional here so callers without a baseline keep
/// capping cleanly; validated as a non-empty string when present and stored
/// on the cell trace.
pub(crate) const REPORT_OPTIONAL_KEYS: [&str; 11] = [
    "map",
    "mistakes",
    "knowledge_used",
    "principles_used",
    "knowledge_wrong",
    "baseline",
    "reaction",
    "skipped",
    "unknowns",
    "found",
    "stopped",
];

pub(crate) const REACTION_VALUES: [&str; 4] = ["confirm", "partial", "challenge", "blocked"];

/// D8 (docs/history/test-doctrine/CONTEXT.md) proof-string separator —
/// three segments joined by `" — "` (space, em dash U+2014, space).
pub(crate) const PROOF_SEPARATOR: &str = " — ";

/// D1/D3 (docs/history/proof-strength-and-expiry/CONTEXT.md) — the closed
/// vocabulary a cap's proof line may record in its RESULT segment. Each
/// value's meaning is written beside it HERE and nowhere else: a meaning
/// restated in a second place is how a closed vocabulary decays back into
/// three free-text values. Checked on the WRITE path only, in
/// [`parse_report_flag`] — see the D2 note on [`parse_tests_proof`].
pub(crate) const PROOF_RESULT_VALUES: [&str; 4] = [
    // the real product or command was driven and its observable result inspected
    "green:live",
    // automated tests passed
    "green:unit",
    // it compiled, type-checked, linted, or a parity/pointer check passed,
    // with nothing executed
    "green:static",
    "green:red-first",
];

pub(crate) fn class_proof_floor(class: Option<&str>) -> &'static str {
    match class {
        Some("bugfix") => "green:red-first",
        Some("release") => "green:live",
        Some("docs" | "research" | "spike" | "content") => "green:static",
        _ => "green:unit",
    }
}

pub(crate) fn cell_proof_floor(cell: &Value, class: Option<&str>) -> Option<&'static str> {
    let role = cell.get("role").and_then(Value::as_str);
    let files: Vec<&str> = cell
        .get("files")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !files.is_empty() && files.iter().all(|f| f.ends_with(".md") || f.starts_with("docs/")) {
        return Some("green:static");
    }
    match role {
        Some("test") => Some(class_proof_floor(class)),
        _ if !files.is_empty() => Some("green:unit"),
        _ => None,
    }
}

pub(crate) fn is_code_cell(cell: &Value) -> bool {
    if cell.get("role").and_then(Value::as_str) == Some("code") {
        return true;
    }
    let files: Vec<&str> = cell
        .get("files")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    !files.is_empty() && !files.iter().all(|f| f.ends_with(".md") || f.starts_with("docs/"))
}

const PROSE_PROOF_WORDS: [&str; 22] = [
    "n/a", "na", "none", "self", "manual", "manually", "checked", "looks", "lgtm", "ok", "okay",
    "tested", "verified", "done", "trust", "skip", "skipped", "trivial", "obvious", "fine", "good", "yes",
];

pub(crate) fn proof_command_is_runnable(command: &str) -> bool {
    let command = js_trim(command).to_lowercase();
    let first = command.split_whitespace().next().unwrap_or("");
    !first.is_empty() && !PROSE_PROOF_WORDS.contains(&first.trim_end_matches([',', '.', ':', ';']))
}

fn has_zero_count_phrase(text: &str, phrase: &str) -> bool {
    let text = text.to_lowercase();
    text.match_indices(phrase).any(|(i, _)| {
        !text[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '.')
    })
}

pub(crate) fn count_before(text: &str, marker: &str) -> Option<u64> {
    let head = text.trim_end().strip_suffix(marker)?;
    head.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

pub(crate) fn libtest_tests_run(proof: &str) -> Option<u64> {
    let lower = proof.to_lowercase();
    let mut total = 0u64;
    let mut seen = false;
    for segment in lower.split("test result:").skip(1) {
        let rest = segment.lines().next().unwrap_or("");
        for part in rest.split(';') {
            let part = part.rsplit('.').next().unwrap_or(part);
            for marker in [" passed", " failed"] {
                if let Some(n) = count_before(part, marker) {
                    total += n;
                    seen = true;
                }
            }
        }
    }
    seen.then_some(total)
}

fn proof_reports_failed_tests(proof: &str) -> bool {
    let lower = proof.to_lowercase();
    lower.split("test result:").skip(1).any(|segment| {
        let rest = segment.lines().next().unwrap_or("");
        rest.trim_start().starts_with("failed")
            || rest.split(';').any(|part| {
                let part = part.rsplit('.').next().unwrap_or(part);
                count_before(part, " failed").is_some_and(|n| n > 0)
            })
    })
}

pub(crate) fn proof_ran_zero_tests(verify: &str, proof: &str) -> bool {
    if let Some(total) = libtest_tests_run(proof) {
        return total == 0;
    }
    if has_zero_count_phrase(proof, "0 passed") || has_zero_count_phrase(proof, "running 0 tests") {
        return true;
    }
    let verify = verify.to_lowercase();
    let names_tests = ["cargo test", "pytest", "npm test", "go test", "vitest", "jest", "node --test"]
        .iter()
        .any(|runner| verify.contains(runner));
    names_tests
        && ["0 tests", "ran 0", "no tests ran", "no tests run"].iter().any(|p| has_zero_count_phrase(proof, p))
}

fn finding_is_closed(finding: &Value) -> bool {
    matches!(
        finding.get("status").and_then(Value::as_str),
        Some("resolved" | "closed" | "fixed" | "wontfix" | "dismissed")
    )
}

fn resolution_names(session: &Value, index: usize, finding: &Value) -> bool {
    let id = finding.get("id").and_then(Value::as_str);
    session
        .get("decision")
        .and_then(|d| d.get("p1_resolutions"))
        .and_then(Value::as_array)
        .is_some_and(|rs| {
            rs.iter().any(|r| {
                let named_cell = r.get("cell").and_then(Value::as_str).is_some_and(|c| !c.trim().is_empty());
                named_cell
                    && match r.get("finding") {
                        Some(Value::String(s)) => Some(s.as_str()) == id || *s == index.to_string(),
                        Some(Value::Number(n)) => n.as_f64() == Some(index as f64),
                        _ => false,
                    }
            })
        })
}

fn session_scopes_cell(session: &Value, cell_id: &str, feature: Option<&str>) -> bool {
    let excluded = session.get("excluded").and_then(Value::as_array).is_some_and(|items| {
        items.iter().any(|e| {
            e.get("type").and_then(Value::as_str) == Some("cell") && e.get("id").and_then(Value::as_str) == Some(cell_id)
        })
    });
    if excluded {
        return false;
    }
    let mut candidate = json!({"cells": [cell_id]});
    if let Some(feature) = feature {
        candidate["feature"] = json!(feature);
    }
    session_covers_candidate(session, &candidate)
}

fn finding_is_for_cell(session: &Value, finding: &Value, cell_id: &str, feature: Option<&str>) -> bool {
    match finding.get("cell") {
        None | Some(Value::Null) => session_scopes_cell(session, cell_id, feature),
        Some(c) => c.as_str() == Some(cell_id),
    }
}

pub(crate) fn open_p1_for_cell(sessions: &[Value], cell_id: &str, feature: Option<&str>) -> Vec<String> {
    let mut open = Vec::new();
    for session in sessions {
        let Some(findings) = session.get("findings").and_then(Value::as_array) else { continue };
        for (i, f) in findings.iter().enumerate() {
            let is_p1 = f.get("severity").and_then(Value::as_str) == Some("P1");
            let for_cell = finding_is_for_cell(session, f, cell_id, feature);
            if is_p1 && for_cell && !finding_is_closed(f) && !resolution_names(session, i, f) {
                let sid = session.get("id").and_then(Value::as_str).unwrap_or("?");
                let fid = f.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("#{i}"));
                open.push(format!("{sid}:{fid}"));
            }
        }
    }
    open
}

pub(crate) fn read_review_sessions(root: &Path) -> Vec<Value> {
    let Ok(rd) = std::fs::read_dir(root.join(".bee").join("reviews")) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .filter_map(|bytes| crate::fsutil::strict_value(&bytes).ok())
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CapProofRule {
    SelfReported,
    ZeroTests,
    OpenP1,
}

impl CapProofRule {
    pub(crate) const ALL: [CapProofRule; 3] = [CapProofRule::SelfReported, CapProofRule::ZeroTests, CapProofRule::OpenP1];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            CapProofRule::SelfReported => "self_reported",
            CapProofRule::ZeroTests => "zero_tests",
            CapProofRule::OpenP1 => "open_p1",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CapProofMode {
    Observe,
    Enforce,
}

pub(crate) fn cap_proof_mode(config: &Value) -> Result<CapProofMode, String> {
    match config.get("cells").and_then(|c| c.get("cap_proof_mode")) {
        None | Some(Value::Null) => Ok(CapProofMode::Observe),
        Some(Value::String(s)) => match s.as_str() {
            "observe" => Ok(CapProofMode::Observe),
            "enforce" => Ok(CapProofMode::Enforce),
            other => Err(format!(
                "config cells.cap_proof_mode is \"{other}\" — it must be observe or enforce. FIX: set cells.cap_proof_mode to observe or enforce in .bee/config.json"
            )),
        },
        Some(_) => Err(
            "config cells.cap_proof_mode must be observe or enforce. FIX: set cells.cap_proof_mode to observe or enforce in .bee/config.json"
                .to_string(),
        ),
    }
}

pub(crate) fn code_cap_check(
    root: &Path,
    id: &str,
    cell: &Value,
    proof_command: &str,
    proof_text: &str,
    verify: &str,
) -> Option<(CapProofRule, String)> {
    if !is_code_cell(cell) {
        return None;
    }
    if !proof_command_is_runnable(proof_command) {
        return Some((CapProofRule::SelfReported, format!(
            "capCell: cell \"{id}\" refused — self-reported proof: the command segment \"{proof_command}\" is not a runnable command. FIX: run the cell's verify command and pass it verbatim as the proof command segment."
        )));
    }
    if proof_reports_failed_tests(proof_text) {
        return Some((CapProofRule::ZeroTests, format!(
            "capCell: cell \"{id}\" refused — the proof records a failing libtest result (\"test result: FAILED\" or a failed count above 0), so the tests did not pass. FIX: fix the failing tests, rerun the verify command, and cap with the green output."
        )));
    }
    if proof_ran_zero_tests(verify, proof_text) {
        return Some((CapProofRule::ZeroTests, format!(
            "capCell: cell \"{id}\" refused — the proof records 0 tests run (\"0 passed\" / \"running 0 tests\"), so nothing was proven. FIX: correct the test filter in the verify command so at least one test runs, run it, and cap with that output."
        )));
    }
    let feature = cell.get("feature").and_then(Value::as_str);
    let open = open_p1_for_cell(&read_review_sessions(root), id, feature);
    if open.is_empty() {
        return None;
    }
    Some((CapProofRule::OpenP1, format!(
        "capCell: cell \"{id}\" refused — {} open P1 review finding(s) ({}). P1 always blocks. FIX: land the fix, then record the review decision with p1_resolutions naming each P1 and the cell that fixed it, or mark the finding status resolved, then retry the cap.",
        open.len(),
        open.join(", ")
    )))
}

pub(crate) fn proof_meets_floor(floor: &str, result: &str) -> bool {
    match floor {
        "green:static" => true,
        "green:unit" => matches!(result, "green:unit" | "green:live" | "green:red-first"),
        _ => result == floor,
    }
}

pub(crate) const LIVE_PROOF_FIX: &str = "FIX without a new run of the app: save the output of the command that already ran to a file in the project under docs/history/<feature>/evidence/ (or the evidence folder the cell uses). When the cell verify is a test, claim green:unit instead.";

pub(crate) fn proof_reason_names_evidence(reason: &str) -> bool {
    reason.split_whitespace().any(|token| {
        token.starts_with("http://")
            || token.starts_with("https://")
            || token.starts_with('/')
            || token.contains("evidence/")
    })
}

pub(crate) fn evidence_bases(root: &Path, feature: Option<&str>) -> [PathBuf; 2] {
    [commit_trailer_history_root(root, feature), root.to_path_buf()]
}

pub(crate) fn proof_clears_floor(
    root: &Path,
    feature: Option<&str>,
    floor: &str,
    result: &str,
    reason: &str,
) -> bool {
    proof_meets_floor(floor, result)
        || (floor == "green:red-first"
            && result == "green:live"
            && live_proof_path(reason).filter(|path| !proof_path_is_url(path)).is_some_and(|path| {
                evidence_bases(root, feature).iter().any(|base| {
                    std::fs::metadata(base.join(path)).is_ok_and(|meta| meta.is_file() && meta.len() > 0)
                })
            }))
}

pub(crate) fn is_tester_cell(cell: &Value) -> bool {
    cell.get("role").and_then(Value::as_str) == Some("test")
}

pub(crate) fn empty_tester_list_refusal(id: &str, commit: &str) -> String {
    format!(
        "capCell: cell \"{id}\" refused — its file list is empty, but commit {commit} carries the trailer \"{}\". FIX: list the files of that commit (--files a.js,b.js, or files_changed in the result file).",
        cell_commit_trailer(id)
    )
}

pub(crate) fn live_proof_path(reason: &str) -> Option<&str> {
    let mut rest = reason;
    loop {
        let (head, tail) = rest.split_once(PROOF_SEPARATOR)?;
        let head = js_trim(head);
        let label = head.strip_prefix("green:live ").map_or(head, js_trim);
        let is_entry_label = !label.contains(char::is_whitespace)
            && label.split_once('@').is_some_and(|(feature, entry)| !feature.is_empty() && !entry.is_empty());
        if is_entry_label {
            return Some(js_trim(tail));
        }
        rest = tail;
    }
}

pub(crate) fn proof_path_is_url(path: &str) -> bool {
    path.starts_with("http://") || path.starts_with("https://")
}

/// parseTestsProof — splits a D8 proof string `<command> — <result> —
/// <scope reason>` into its three segments, splitting on the FIRST TWO
/// occurrences of [`PROOF_SEPARATOR`] only, so the reason segment may
/// itself contain the same separator. `None` when fewer than two
/// separators are found, or any segment trims to empty.
///
/// This parser checks SHAPE only and is deliberately blind to
/// [`PROOF_RESULT_VALUES`]. D2 (docs/history/proof-strength-and-expiry):
/// the READ path — `feature_proof_check` (proof.rs) — calls this same
/// function over already-capped cells, so a vocabulary check HERE would
/// retroactively refuse the ~200 historical caps that carry a bare
/// `green`. The vocabulary is checked in [`parse_report_flag`] instead, on
/// the tuple this returns, write path only. That inaction IS the write/read
/// split; do not "fix" it by moving the check down here.
///
/// D4 (docs/history/pi-harness-workflow-parity/CONTEXT.md): this same parsed
/// proof tuple feeds both command validation against cell.verify and the four
/// structured trace proof fields (`verify_command`, `verify_output`,
/// `verify_passed`, `verification_evidence`) on a successful cap.
pub(crate) fn parse_tests_proof(s: &str) -> Option<(String, String, String)> {
    parse_tests_proof_for(s, "")
}

pub(crate) fn parse_tests_proof_for(s: &str, verify: &str) -> Option<(String, String, String)> {
    let verify = js_trim(verify);
    if !verify.is_empty()
        && let Some(rest) = s.strip_prefix(verify).and_then(|r| r.strip_prefix(PROOF_SEPARATOR))
    {
        let (result, reason) = rest.split_once(PROOF_SEPARATOR)?;
        let (result, reason) = (js_trim(result), js_trim(reason));
        if result.is_empty() || reason.is_empty() {
            return None;
        }
        return Some((verify.to_string(), result.to_string(), reason.to_string()));
    }
    let first = s.find(PROOF_SEPARATOR)?;
    let (command, rest) = s.split_at(first);
    let rest = &rest[PROOF_SEPARATOR.len()..];
    let second = rest.find(PROOF_SEPARATOR)?;
    let (result, reason) = rest.split_at(second);
    let reason = &reason[PROOF_SEPARATOR.len()..];
    let command = js_trim(command);
    let result = js_trim(result);
    let reason = js_trim(reason);
    if command.is_empty() || result.is_empty() || reason.is_empty() {
        return None;
    }
    Some((command.to_string(), result.to_string(), reason.to_string()))
}

/// parseReportFlag — `--report`'s raw JSON string validated against the
/// worker Result-form shape. `outcome`/`commit` are non-empty strings;
/// `files`/`deviations` are arrays (their own element shape is the
/// worker's business, not this gate's); `tests` is a D8 proof string
/// `<command> — <result> — <scope reason>` (three non-empty segments,
/// split on the FIRST TWO ` — ` separators only, so the reason may itself
/// carry the same separator) — never the retired `boundary`/`undeclared`
/// enum. A result segment reading `red` refuses the cap outright (D6's
/// spirit: a red is fix-first, never a done), and every other result
/// segment must be one of [`PROOF_RESULT_VALUES`] (D1). Every refusal names the
/// offending key so a cold reader fixes it without re-deriving the shape
/// from this function.
pub(crate) fn parse_report_flag(raw: &str, verify: &str) -> MR<Value> {
    let parsed: Value = serde_json::from_str(raw)
        .map_err(|e| Fail::Thrown(format!("cells finish: --report is not valid JSON: {e}")))?;
    let Value::Object(mut map) = parsed else {
        return Err(Fail::Thrown(format!(
            "cells finish: --report must be a JSON object with keys {}.",
            REPORT_KEYS.join(", ")
        )));
    };
    let mut problems: Vec<String> = Vec::new();
    for key in map.keys() {
        if !REPORT_KEYS.contains(&key.as_str()) && !REPORT_OPTIONAL_KEYS.contains(&key.as_str()) {
            problems.push(format!(
                "cells finish: --report has unknown key \"{key}\" — only {} (plus the optional {}) are allowed.",
                REPORT_KEYS.join(", "),
                REPORT_OPTIONAL_KEYS.join(", ")
            ));
        }
    }
    for key in ["outcome", "tests", "deviations"] {
        if !map.contains_key(key) {
            problems.push(format!(
                "cells finish: --report is missing required key \"{key}\"."
            ));
        }
    }
    match map.get("outcome") {
        None => {}
        Some(Value::String(s)) if !js_trim(s).is_empty() => {}
        _ => {
            problems.push(
                "cells finish: --report key \"outcome\" must be a non-empty string.".to_string())
        }
    }
    match map.get("commit") {
        None => {}
        Some(Value::String(s)) if !js_trim(s).is_empty() => {}
        _ => {
            problems.push(
                "cells finish: --report key \"commit\" must be a non-empty string.".to_string())
        }
    }
    match map.get("files") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"files\" must be an array.".to_string())
        }
    }
    match map.get("deviations") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"deviations\" must be an array.".to_string())
        }
    }
    // reflection-becomes-lesson: `mistakes` is optional, but a `mistakes` that
    // is not an array is a typo, not an answer — and the shape is refused here
    // rather than silently read as "no mistakes", which would turn a worker's
    // written mistake into the clean-run statement. This widens no existing
    // refusal: before this key existed, ANY spelling of it was refused
    // outright as an unknown key.
    match map.get("mistakes") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"mistakes\" must be an array — one entry per mistake, each \"<what went wrong> — <what would have been better> — <fix-at>\" (fix-at is one of architecture | check | doctrine | none) or {wrong, better, fix_at}; an empty array states that this cell hit none.".to_string())
        }
    }
    match map.get("knowledge_used") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"knowledge_used\" must be an array — one entry per concept that changed a decision, each \"<docs/knowledge path> — <the decision it changed>\"; an empty array states that no concept changed a decision.".to_string())
        }
    }
    match map.get("principles_used") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"principles_used\" must be an array — one entry per class principle that changed a decision, each \"<slug> — <the decision it changed>\"; an empty array states that no principle changed a decision.".to_string())
        }
    }
    match map.get("knowledge_wrong") {
        None | Some(Value::Array(_)) => {}
        _ => {
            problems.push(
                "cells finish: --report key \"knowledge_wrong\" must be an array — one entry per loaded concept that misled this cell and was not fixed in its commit, each \"<docs/knowledge path> — <what was wrong>\"; omit the key when there is none.".to_string())
        }
    }
    // proof-honesty D4 (decision f4261145): `baseline` is optional, but
    // when present it must be a non-empty string. Any other JSON type, or
    // an empty/whitespace string, is refused by name with a fix line.
    // Absent is legal and distinct from empty.
    match map.get("baseline") {
        None => {}
        Some(Value::String(s)) if !js_trim(s).is_empty() => {}
        _ => {
            problems.push(
                "cells finish: --report key \"baseline\" must be a non-empty string — name what the same proof command produced on the base commit, or omit the key entirely.".to_string())
        }
    }
    if let Some(value) = map.get("reaction") {
        let lowered = match value {
            Value::String(s) => Some(js_trim(s).to_lowercase()),
            _ => {
                problems.push(format!(
                    "cells finish: --report key \"reaction\" must be a string — the worker's stance toward the brief, one of {}.",
                    REACTION_VALUES.join(", ")
                ));
                None
            }
        };
        if let Some(lowered) = lowered {
            if !REACTION_VALUES.contains(&lowered.as_str()) {
                problems.push(format!(
                    "cells finish: --report key \"reaction\" must be one of {} — the worker's stance toward the brief.",
                    REACTION_VALUES.join(", ")
                ));
            }
            map.insert("reaction".into(), Value::String(lowered));
        }
    }
    for key in ["skipped", "unknowns", "found"] {
        match map.get(key) {
            None => {}
            Some(Value::Array(items))
                if items
                    .iter()
                    .all(|item| matches!(item, Value::String(s) if !js_trim(s).is_empty())) => {}
            _ => {
                problems.push(format!(
                    "cells finish: --report key \"{key}\" must be an array of non-empty strings — [] states none, an absent key states no answer."
                ))
            }
        }
    }
    match map.get("stopped") {
        None => {}
        Some(Value::String(s)) if !js_trim(s).is_empty() => {}
        _ => {
            problems.push(
                "cells finish: --report key \"stopped\" must be a non-empty string — name the part of the cell not done and the evidence for it.".to_string())
        }
    }
    if matches!(map.get("reaction"), Some(Value::String(r)) if r == "partial")
        && !map.contains_key("stopped")
    {
        problems.push(
            "cells finish: --report key \"reaction\" is \"partial\" without \"stopped\" — add \"stopped\": \"<the part not done> — <evidence>\"."
                .to_string());
    }
    // D8 (docs/history/test-doctrine/CONTEXT.md): a cap's own proof lives
    // WITH the cell, not in a fixed enum — `tests` is a proof string
    // `<command> — <result> — <scope reason>`, written by the agent that
    // ran it. The retired `boundary`/`undeclared` enum (decision 13ce1858,
    // test-cadence-boundary D1a — "a cap never claims green/red, the
    // boundary is the only place a test process runs") is refused by name
    // with a remedy teaching the new form, so a cold worker learns the
    // proof-string contract instead of guessing why the old value stopped
    // working. A well-formed proof string whose result segment reads
    // literally `red` still refuses — D6's spirit: a red is fix-first,
    // never a done.
    match map.get("tests") {
        None => {}
        Some(Value::String(s)) if s == "boundary" || s == "undeclared" => {
            problems.push(format!(
                "cells finish: --report key \"tests\" no longer accepts \"{s}\" — the boundary/undeclared enum is retired. Record a proof string instead: \"<command> — <result> — <scope reason>\" (e.g. \"cargo test -p bee — green:unit — touched close.rs\"). In a no-test-sentinel repo, name the command segment \"none\" and put the parity/docs proof used in the reason segment (e.g. \"none — green:static — regen parity check only\")."
            ))
        }
        Some(Value::String(s)) => match parse_tests_proof_for(s, verify) {
            Some((_, result, _)) if result == "red" => {
                problems.push(
                    "cells finish: --report key \"tests\" result segment is \"red\" — a red is fix-first, never a cap. Fix the failure, re-run the proof, and cap with a passing result.".to_string())
            }
            // D1 (docs/history/proof-strength-and-expiry/CONTEXT.md): the
            // result segment is closed over `PROOF_RESULT_VALUES`, checked
            // HERE — on the tuple, beside `red`, write path only — so the
            // read path keeps accepting historical bare-`green` caps (D2).
            // The refusal names the whole legal set, `ROUTE_CLASS_VALUES`
            // style, because this message is what a cold worker fixes from.
            Some((_, result, _)) if !PROOF_RESULT_VALUES.contains(&result.as_str()) => {
                problems.push(format!(
                    "cells finish: --report key \"tests\" result segment is \"{result}\" — a cap records HOW the change was shown to work, so the result must be one of {} (a bare \"green\" no longer says which).",
                    PROOF_RESULT_VALUES.join(", ")
                ))
            }
            Some((_, result, reason))
                if result == "green:live"
                    && live_proof_path(&reason).is_none()
                    && !proof_reason_names_evidence(&reason) =>
            {
                problems.push(format!(
                    "cells finish: --report key \"tests\" result \"green:live\" names no evidence locator in its scope reason. {LIVE_PROOF_FIX}"
                ))
            }
            Some(_) => {}
            None => {
                problems.push(
                    "cells finish: --report key \"tests\" must be a proof string \"<command> — <result> — <scope reason>\" — three non-empty segments separated by \" — \" (e.g. \"cargo test -p bee — green:unit — touched close.rs\")."
                        .to_string())
            }
        },
        _ => {
            problems.push(
                "cells finish: --report key \"tests\" must be a proof string \"<command> — <result> — <scope reason>\"."
                    .to_string())
        }
    }
    match problems.as_slice() {
        [] => Ok(Value::Object(map)),
        [one] => Err(Fail::Thrown(one.clone())),
        many => Err(Fail::Thrown(format!(
            "cells finish: --report has {} errors:\n- {}",
            many.len(),
            many.iter()
                .map(|p| p.strip_prefix("cells finish: ").unwrap_or(p))
                .collect::<Vec<_>>()
                .join("\n- ")
        ))),
    }
}

// ─── D6 (docs/history/hook-teeth/CONTEXT.md) — the cell commit trailer ────
//
// `cells finish` refuses to cap a cell whose files_changed is non-empty
// unless a commit carrying a `cell: <id>` trailer line exists in the RECENT
// history of the feature's own branch — bee's one-commit-per-cell rule
// (AGENTS.md "Care for the session"), made mechanical. `--commit-pending
// <reason>` escapes it, D2's `--fix-first` convention: the reason lands on
// the cap's own trace, never silently.
//
// Branch resolution matters here in a way it would not for an arbitrary
// feature: THIS very feature's `cells finish` calls typically run from the
// MAIN checkout (bee-swarming's worker convention dispatches a worker whose
// `bee cells finish` call reaches the shared store), while the worker's own
// commits land on the FEATURE's WORKTREE branch — never on main. Scanning
// `root`'s own HEAD history in that case would see the wrong branch
// entirely and refuse every legitimate cap. `find_granted_worktree_for_feature`
// (verbs/status_full/topology.rs, landed for ct-1's re-lane worktree block —
// see state_group/workflows.rs's `route_worktree_block`) is exactly the
// bidirectional gitdir walk that answers "does this feature have a granted
// worktree, and where is it" without a second implementation of that
// resolution, so it is reused here rather than re-derived. When no grant
// exists for the feature (an ordinary same-checkout feature, or one with no
// worktree split at all), the CURRENT checkout's own HEAD history is the
// right — and only — thing to scan.

/// The bounded window D6 scans, nearest-to-HEAD first (`git log`'s own
/// order): `cells finish` cap-checks a cell that was JUST claimed and
/// worked, so the qualifying commit is always near HEAD. Walking the WHOLE
/// branch history would cost real time on a long-lived repo for zero added
/// correctness — the same "bounded window" tradeoff D2's red-base read
/// (`.bee/logs/test-results.json`, a single record rather than a log) makes
/// in its own idiom.
pub(crate) const COMMIT_TRAILER_WINDOW: u32 = 50;

/// `cell: <id>` — the ONE trailer shape D6 recognizes, matched as an exact
/// (trimmed) whole line inside a commit's FULL message body, never a
/// substring match: a commit that merely mentions the cell id in prose
/// ("touch up bh-6 handling") must not satisfy this.
pub(crate) fn cell_commit_trailer(id: &str) -> String {
    format!("cell: {id}")
}

/// The history root D6 scans for `feature`: the granted worktree's HEAD
/// history when one exists for it, else `fallback_root`'s own HEAD history.
/// `fallback_root` is the store root `cap_cell_from_flags` already has in
/// hand — the ordinary-checkout case needs no extra resolution at all.
pub(crate) fn commit_trailer_history_root(fallback_root: &Path, feature: Option<&str>) -> PathBuf {
    if let Some(feature) = feature
        && let Some((_, worktree_root)) =
            crate::verbs::status_full::find_granted_worktree_for_feature(fallback_root, feature)
        {
            return PathBuf::from(worktree_root);
        }
    fallback_root.to_path_buf()
}

/// `git log -n <window> --format=%B%x00` over `cwd`'s HEAD. `%B` is the
/// full, UNWRAPPED message body (never `%s`/`%b`'s subject/body split, which
/// could fold a trailer line into the subject and hide it from a
/// line-by-line scan); the `%x00` separator keeps one commit's body from
/// bleeding into the next when splitting the combined output back apart. A
/// git that cannot be spawned, a `cwd` with no commits yet, or any other
/// non-zero exit answers `false` — fail CLOSED, matching this check's own
/// "unless --commit-pending" contract: an unprovable history is never
/// silently treated as satisfying the rule, it is proven or escaped.
///
/// Shells out through `crate::verbs::worktree::run_git` — the crate's own
/// `spawnSync('git', argv, {cwd})` pattern (worktree-store.mjs runGit, no
/// shell involved) — rather than a second ad-hoc git invocation style.
pub(crate) fn commit_trailer_present(cwd: &Path, id: &str) -> bool {
    commit_with_trailer(cwd, id).is_some()
}

pub(crate) fn commit_with_trailer(cwd: &Path, id: &str) -> Option<String> {
    let window = COMMIT_TRAILER_WINDOW.to_string();
    let out = crate::verbs::worktree::run_git(cwd, &["log", "-n", &window, "--format=%H%n%B%x00"]);
    if out.status != Some(0) {
        return None;
    }
    let trailer = cell_commit_trailer(id);
    out.stdout.unwrap_or_default().split('\u{0}').find_map(|record| {
        let (sha, body) = record.trim_start().split_once('\n')?;
        body.lines().any(|line| js_trim(line) == trailer).then(|| sha.to_string())
    })
}

// ─── FULL-door topology (wf-1) ──────────────────────────────────────────────
// `cells finish`'s own split of `resolve_store_root_worktree`'s
// `StoreRoots`, per the logged decision: the cell record and its claim
// resolve at MAIN — one ledger, and the claim being validated already lives
// there; the hold-release topology is `StoreRoots::hold_topology()`
// unchanged (roots.rs:541-551). decision 13ce1858 (test-cadence-boundary
// D1) dropped this function's third return value, the calling worktree's
// own root — it existed only as the declared test command's cwd, and the
// cap no longer runs that command at all. A pure function of `StoreRoots`
// — no cwd read — so it is exercisable directly against a
// `resolve_store_root_worktree` fixture, the same shape
// reservations/tests.rs's `hold_topology_matches_node_for_every_checkout_kind`
// already uses.
pub(crate) fn finish_topology(roots: &StoreRoots) -> (PathBuf, Option<(PathBuf, String)>) {
    let cells_root = roots.main_root();
    let topo = roots.hold_topology();
    (cells_root, topo)
}

// ─── reservations-release subset (finish's release half) ───────────────────
// Provenance: lib/reservations.mjs release/listReservations + bee.mjs
// releaseReservationsForAgent, mirrored from verbs/reservations.rs's own
// release_exec (those fns are module-private there; this copy keeps cells.rs
// self-contained per the one-file rule).

pub(crate) const CROSS_WORKTREE_HOLDS_LOCK: &str = "cross-worktree-holds";

pub(crate) fn sha256_hex(s: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(s.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub(crate) fn holds_ledger_path(root: &Path) -> PathBuf {
    root.join(".bee").join("runtime").join("cross-worktree-holds.json")
}

/// worktree-holds.mjs readStore — `readJson(path, null)` then a shape check
/// that turns anything without an array `holds` into `{holds: []}`. A corrupt
/// ledger warns and takes that same `{holds: []}` fallback (Node's `null`
/// fallback reached it through `!store`). Null hold ENTRIES still delegate:
/// that is a JS-exotic shape, not a parse failure.
pub(crate) fn read_holds_store(root: &Path) -> MR<Value> {
    let ledger = holds_ledger_path(root);
    let store = match read_json(&ledger) {
        ReadJson::Missing => None,
        ReadJson::Corrupt => {
            warn_corrupt_json_once(&ledger);
            None
        }
        ReadJson::Parsed(v) => Some(rsv::js_numberify(&v).map_err(|_| Fail::Delegate)?),
    };
    let ok_shape = store
        .as_ref()
        .map(|s| matches!(s.get("holds"), Some(Value::Array(_))))
        .unwrap_or(false);
    if !ok_shape {
        return Ok(json!({ "holds": [] }));
    }
    let store = store.unwrap();
    if let Some(Value::Array(holds)) = store.get("holds")
        && holds.iter().any(|h| h.is_null()) {
            return Err(Fail::Delegate);
        }
    Ok(store)
}

pub(crate) fn list_path_lease_records(root: &Path) -> MR<Vec<Map<String, Value>>> {
    let control = control_root(root)?;
    let leases_root = control.join(".bee").join("runtime").join("leases");
    let mut out = Vec::new();
    for dir in [leases_root.join("cells"), leases_root.join("paths")] {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") {
                continue;
            }
            let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
            if !is_file {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(dir.join(&name))
                && let Ok(parsed) = serde_json::from_str::<Value>(&text) {
                    // readLeaseSafe: corrupt silently skipped (no warn in Node).
                    if let Value::Object(m) = rsv::js_numberify(&parsed).map_err(|_| Fail::Delegate)? {
                        let is_path =
                            matches!(m.get("resource"), Some(Value::String(s)) if s.starts_with("path:"));
                        if is_path {
                            out.push(m);
                        }
                    }
                }
        }
    }
    Ok(out)
}

pub(crate) fn path_lease_file(control_root: &Path, raw_path_id: &str) -> PathBuf {
    let canonical = rsv::res_normalize_path(raw_path_id);
    let resource_key = format!("path:{canonical}");
    control_root
        .join(".bee")
        .join("runtime")
        .join("leases")
        .join("paths")
        .join(format!("{}.json", sha256_hex(&resource_key)))
}

pub(crate) fn lease_record_expired(rec: &Map<String, Value>, now: f64) -> MR<bool> {
    match rec.get("expires_at") {
        None | Some(Value::Null) => Ok(false),
        Some(v) => match rsv::date_parse_val(Some(v)).map_err(|_| Fail::Delegate)? {
            None => Ok(false),
            Some(ms) => Ok(ms <= now),
        },
    }
}

pub(crate) struct ResvLite {
    pub(crate) agent: Option<Value>,
    pub(crate) cell: Option<Value>,
    pub(crate) path: String,
    pub(crate) session: Option<Value>,
}

pub(crate) fn lease_to_resv_lite(rec: &Map<String, Value>) -> MR<ResvLite> {
    let resource = match rec.get("resource") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err(Fail::Delegate),
    };
    let agent = rec.get("workspace_id").map(|w| match w {
        Value::String(s) if s.starts_with("agent:") => Value::String(s["agent:".len()..].to_string()),
        other => other.clone(),
    });
    let session = match rec.get("session_id") {
        Some(v) if js_truthy(v) && !matches!(v, Value::String(s) if s == rsv::SESSIONLESS_SESSION_ID) => {
            Some(v.clone())
        }
        _ => None,
    };
    Ok(ResvLite {
        agent,
        cell: rec.get("workflow_id").cloned(),
        path: resource["path:".len()..].to_string(),
        session,
    })
}

pub(crate) struct ReleaseOutcome {
    pub(crate) paths: Vec<String>,
    /// Mirrors Node's holdsReleased (reservations-release parity); the finish
    /// text/result never surfaces it — kept for the ledger write's own count.
    #[allow(dead_code)]
    pub(crate) holds_released: u64,
}

/// bee.mjs releaseReservationsForAgent(root, agent, cell) — matched-rows
/// derivation, local lease release, {cell, session}-scoped ledger release.
///
/// `topo` is `StoreRoots::hold_topology()` (wf-1) — `(main_root, holder)`,
/// `None` for an ungranted linked worktree — replacing the ordinary-only
/// assumption (ledger at `root`, holder hardcoded `"main"`) this used to
/// carry unconditionally, matching `verbs/reservations/release.rs`'s own
/// `release_exec` topology gate: no topology, no lock, no ledger read, the
/// ledger step skipped entirely rather than silently guarding an empty one.
/// The local lease release (`control_root(root)`) is unaffected — leases
/// always live off `root`, independent of the ledger's own home.
pub(crate) fn release_reservations_for_agent(
    topo: Option<(&Path, &str)>,
    root: &Path,
    agent: &str,
    cell_id: &str,
) -> MR<ReleaseOutcome> {
    let now = rsv::now_ms();
    let records = list_path_lease_records(root)?;
    let mut matched: Vec<ResvLite> = Vec::new();
    for rec in &records {
        if lease_record_expired(rec, now)? {
            continue; // activeOnly
        }
        let resv = lease_to_resv_lite(rec)?;
        let agent_match = matches!(&resv.agent, Some(Value::String(s)) if s == agent);
        let cell_match =
            matches!(&resv.cell, Some(v) if v == &Value::String(cell_id.to_string()));
        if agent_match && cell_match {
            matched.push(resv);
        }
    }
    let mut pairs: Vec<(Value, Option<Value>)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for r in &matched {
        let Some(cell_v) = r.cell.as_ref().filter(|c| js_truthy(c)) else { continue };
        let session_v = r.session.as_ref().filter(|s| js_truthy(s)).cloned();
        let key = format!(
            "{}::{}",
            jsjson::js_to_string(cell_v),
            session_v.as_ref().map(jsjson::js_to_string).unwrap_or_default()
        );
        if !seen.contains(&key) {
            seen.push(key);
            pairs.push((cell_v.clone(), session_v));
        }
    }

    // reservations.mjs release(root, {agent, cell}).
    let control = control_root(root)?;
    let trimmed_agent = js_trim(agent);
    for rec in &records {
        let lease_agent = match rec.get("workspace_id") {
            Some(Value::String(s)) if s.starts_with("agent:") => {
                Value::String(s["agent:".len()..].to_string())
            }
            Some(other) => other.clone(),
            None => continue,
        };
        if !matches!(&lease_agent, Value::String(s) if s == trimmed_agent) {
            continue;
        }
        let matches_cell = matches!(
            rec.get("workflow_id"),
            Some(v) if v == &Value::String(cell_id.to_string())
        );
        if !matches_cell {
            continue;
        }
        let resource = match rec.get("resource") {
            Some(Value::String(s)) => s.clone(),
            _ => continue,
        };
        let file = path_lease_file(&control, &resource["path:".len()..]);
        match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Fail::Thrown(format!("{e}"))),
        }
    }

    // xwh-2/gfb-1: ledger release per {cell, session} pair, gated on a
    // hold-worthy topology (wf-1). `None` — an ungranted linked worktree —
    // skips the whole ledger step, same as reservations::release_exec.
    let mut holds_released: u64 = 0;
    if let Some((main_root, holder)) = topo {
        for (cell_v, session_v) in &pairs {
            // hha-2 (docs/history/hold-holder-attribution/plan.md): the rows
            // this cap clears belong to whoever owns the CELL, not to the
            // checkout typing `cells finish` — and that command typically
            // runs from MAIN for a cell whose work happened inside a granted
            // worktree (see the D6 note above), which is exactly the row hha-1
            // now stamps with that worktree. Filtering by the acting holder
            // here would make those rows ones main could never clear.
            let owner =
                rsv::cell_hold_owner(main_root, holder, &jsjson::js_to_string(cell_v))
                    .map_err(|_| Fail::Delegate)?;
            let mut guard = acquire_named_lock(main_root, CROSS_WORKTREE_HOLDS_LOCK)?;
            let outcome = (|| -> MR<u64> {
                let mut store = read_holds_store(main_root)?;
                let released_at = utc_now();
                let mut count: u64 = 0;
                if let Some(Value::Array(holds)) = store.get_mut("holds") {
                    for hold in holds.iter_mut() {
                        let unreleased = matches!(hold.get("released_at"), None | Some(Value::Null));
                        if !unreleased {
                            continue;
                        }
                        if !matches!(hold.get("holder"), Some(Value::String(s)) if s == &owner.holder)
                        {
                            continue;
                        }
                        if let Some(s) = session_v
                            && !matches!(hold.get("session"), Some(v) if v == s) {
                                continue;
                            }
                        if !matches!(hold.get("cell"), Some(v) if v == cell_v) {
                            continue;
                        }
                        if let Value::Object(m) = hold {
                            m.insert("released_at".into(), Value::String(released_at.clone()));
                        }
                        count += 1;
                    }
                }
                if count > 0 {
                    write_json_atomic(&holds_ledger_path(main_root), &store)
                        .map_err(|e| Fail::Thrown(format!("{e}")))?;
                }
                Ok(count)
            })();
            guard.release();
            holds_released += outcome?;
        }
    }

    let mut paths: Vec<String> = Vec::new();
    for r in &matched {
        if !paths.contains(&r.path) {
            paths.push(r.path.clone());
        }
    }
    Ok(ReleaseOutcome { paths, holds_released })
}

// RETIRED at the R6 cutover: the cap-time impact-registry cross-check (E1).
// It queried `scripts/impact-registry.json` — a suite-impact graph derived
// by parsing `scripts/run_verify.mjs` and the `.mjs` import closure — to warn
// when a cell's verify command missed a direct-edge Node suite. Both the
// registry and the graph it was derived from are gone with the Node tree, and
// the cargo suite that replaced them runs whole in ~20s, so there is no
// filtering left to advise about. `trace.warnings` keeps its slot (existing
// capped cells carry it) but this producer no longer exists.

// ─── fa-1: diff-vs-test advisory ────────────────────────────────────────────
// A NEW producer for the `trace.warnings` slot the E1 retirement above left
// empty: a large commit that touches no test-shaped path is worth a nudge.
// Runs at the GREEN-cap path of `cells finish` alone (the caller gates this
// on `finish`, mirroring D6's own "finish only" scoping) — every earlier
// door (test-green, commit-trailer, lane/worker checks) already let the cap
// through by the time this producer runs, so it can only ever ADD a line to
// `trace.warnings` and print that SAME line once to stderr; it never touches
// the exit code, the cap outcome, or any other part of the result shape.
// Every git failure — no git on PATH, HEAD's body doesn't carry THIS cell's
// own `cell: <id>` trailer, numstat unreadable — is a silent skip: this is
// best-effort telemetry, never a second gate alongside D6's real one.

/// The default for config key `finish.advisory_untested_lines` —
/// `{finish: {advisory_untested_lines: N}}` in `.bee/config.json`, the same
/// nested-object shape `guards.write_policy`
/// (write_guard/checks.rs `resolve_write_policy_mode`) already establishes
/// for a dotted doc-facing key name. `0` is the documented disable, never a
/// "run always" typo — the producer checks for it explicitly before doing
/// any git work.
pub(crate) const DEFAULT_ADVISORY_UNTESTED_LINES: u64 = 150;

/// advisoryUntestedLinesThreshold — absent/null/non-numeric/negative all
/// fall back to the default silently (`resolve_write_policy_mode`'s own
/// posture for a single-scalar nested key, not `capture_queue_threshold`'s
/// warn-and-fallback: a malformed advisory threshold is worth exactly one
/// nudge line, never a stderr warning of its own).
pub(crate) fn advisory_untested_lines_threshold(config: &Map<String, Value>) -> u64 {
    match config.get("finish").and_then(|f| f.get("advisory_untested_lines")) {
        Some(Value::Number(n)) => match n.as_u64() {
            Some(v) => v,
            None => DEFAULT_ADVISORY_UNTESTED_LINES,
        },
        _ => DEFAULT_ADVISORY_UNTESTED_LINES,
    }
}

/// headCommitCarriesTrailer — unlike [`commit_trailer_present`]'s
/// `COMMIT_TRAILER_WINDOW`-commit scan (D6 only needs to prove a qualifying
/// commit exists SOMEWHERE near HEAD), the advisory describes the diff of
/// the ONE commit the one-commit-per-cell convention names as THIS cell's
/// own: HEAD, and HEAD alone. A HEAD whose body does not carry the exact
/// trailer line (an unrelated commit landed on top, `--commit-pending`
/// escaped D6's own check entirely, this checkout has no commits yet, git
/// itself is missing) answers `false` — the producer only ever describes a
/// commit it is confident belongs to `id`.
pub(crate) fn head_commit_carries_trailer(cwd: &Path, id: &str) -> bool {
    let out = crate::verbs::worktree::run_git(cwd, &["log", "-1", "--format=%B"]);
    if out.status != Some(0) {
        return false;
    }
    let trailer = cell_commit_trailer(id);
    out.stdout.unwrap_or_default().lines().any(|line| js_trim(line) == trailer)
}

/// One `git show --numstat` row: `<added>\t<deleted>\t<path>`.
pub(crate) struct NumstatRow {
    pub(crate) added: u64,
    pub(crate) deleted: u64,
    pub(crate) path: String,
}

/// headCommitNumstat — `git show -1 --numstat --format=` HEAD: one row per
/// changed path, no commit-message preamble (`--format=` empty — the same
/// "spawn once, parse exactly what was asked for" posture
/// [`commit_trailer_present`]'s `%B`-only spawn already takes, rather than a
/// second ad-hoc parse of git's default log format). A binary file's
/// `-\t-\tpath` row parses both fields as `0`: line counts are not
/// observable for it, and treating the dash as "large" would be a false
/// positive this producer has no way to justify. `None` on any non-zero git
/// exit (no git, no HEAD, a detached/empty repo) — the caller treats that
/// exactly like every other silent-skip path.
pub(crate) fn head_commit_numstat(cwd: &Path) -> Option<Vec<NumstatRow>> {
    let out = crate::verbs::worktree::run_git(cwd, &["show", "-1", "--numstat", "--format="]);
    if out.status != Some(0) {
        return None;
    }
    let mut rows = Vec::new();
    for line in out.stdout.unwrap_or_default().lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let (Some(added), Some(deleted), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
            continue; // an unparsable row is skipped, not fatal to the whole read
        };
        rows.push(NumstatRow {
            added: added.parse().unwrap_or(0),
            deleted: deleted.parse().unwrap_or(0),
            path: path.to_string(),
        });
    }
    Some(rows)
}

/// pathLooksLikeTest — four shapes, any one of which qualifies a changed
/// path as test-shaped: a path SEGMENT (a `/`-split component, so
/// `contest/a.rs` and `latest.rs` never false-positive on a `test`
/// substring) named exactly `test` or `tests`; the bare filename
/// `tests.rs`; or a filename carrying `_test.` / `.test.` anywhere before
/// its extension (`foo_test.rs`, `foo.test.ts`).
pub(crate) fn path_looks_like_test(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').collect();
    if segments.iter().any(|s| *s == "test" || *s == "tests") {
        return true;
    }
    let filename = segments.last().copied().unwrap_or("");
    filename == "tests.rs" || filename.contains("_test.") || filename.contains(".test.")
}

/// advisoryUntestedLinesLine — the ONE stderr line this producer ever
/// prints, and byte-identical to the ONE line appended to `trace.warnings`
/// (a single representation, never a stderr copy plus a differently-worded
/// trace copy).
pub(crate) fn advisory_untested_lines_line(total_lines: u64, threshold: u64) -> String {
    format!(
        "advisory: this cap's commit changes {total_lines} line(s) (over the {threshold}-line finish.advisory_untested_lines threshold) but touches no test-shaped path — consider adding test coverage."
    )
}

/// diffVsTestAdvisory — the producer itself. `None` on every silent-skip
/// path: the threshold is `0` (disabled), HEAD doesn't carry `id`'s own
/// trailer, numstat is unreadable, at least one changed path already looks
/// test-shaped, or the total changed-line count does not exceed the
/// threshold. `Some(line)` is the one line the caller both prints to
/// stderr and appends to `trace.warnings` — this function has no other
/// side effect and never returns an `Err`.
pub(crate) fn diff_vs_test_advisory(cwd: &Path, id: &str, threshold: u64) -> Option<String> {
    if threshold == 0 {
        return None;
    }
    if !head_commit_carries_trailer(cwd, id) {
        return None;
    }
    let rows = head_commit_numstat(cwd)?;
    if rows.iter().any(|r| path_looks_like_test(&r.path)) {
        return None;
    }
    let total: u64 = rows.iter().map(|r| r.added + r.deleted).sum();
    if total <= threshold {
        return None;
    }
    Some(advisory_untested_lines_line(total, threshold))
}

// ─── delegation pre-scans ──────────────────────────────────────────────────
// The mutators must never return None after an output or a write, so the
// JS-exotic store shapes that still delegate (an array where a record is
// expected, a string/array `trace`) are probed up front; Thrown-class
// outcomes are ignored here (the real flow reproduces them at Node's own
// point in the order).
//
// CUTOVER: `prescan_cells_store` used to walk EVERY active and archived cell
// file so a corrupt one could delegate before any output. Corrupt JSON is
// native now, and that walk would have warned about cell files the command
// never reads — so it is deleted rather than kept as a second, louder read.
// The probes that survive read exactly the file the flow reads, and
// `warn_corrupt_json_once` keeps that from printing twice.

pub(crate) fn delegate_only<T>(result: MR<T>) -> MR<()> {
    match result {
        Err(Fail::Delegate) => Err(Fail::Delegate),
        _ => Ok(()),
    }
}

pub(crate) fn prescan_claim(root: &Path, id: &str) -> MR<()> {
    let control = control_root(root)?;
    if id_pattern_ok(id) {
        delegate_only(read_claim(&control, id))?;
    }
    Ok(())
}

// ─── slp-advisor-nudge an-3: the cap path's advisor-nudge arm (9e5eda5b) ───

/// Pinned prefix of the cap-path advisor-nudge refusal headline
/// (message-contract test: `cap_refuses_while_an_advisor_nudge_for_the_cells_
/// feature_is_unanswered`, verbs/cells/tests.rs). It reads `capCell: …` like
/// every other refusal this door emits, rather than borrowing the close
/// door's own `CLOSE_ADVISOR_NUDGE_DEBT_PREFIX`: a reader looking at a
/// refused cap must see WHICH verb refused, in its own voice.
pub(crate) const CAP_ADVISOR_NUDGE_DEBT_PREFIX: &str = "capCell: advisor nudge debt for";

/// The cap door's advisor-nudge refusal text, or `None` when this cell's
/// feature owes nothing. 9e5eda5b arms the debt at the CELL level too, and
/// this is that tooth: the cap is where the obligation bites first, long
/// before `bee close` or `bee worktree merge` ever run.
///
/// The count is `feature_advisor_nudge_debt` (verbs/supervisor.rs) and
/// nothing else — the SAME function both boundary doors call. One obligation
/// read three ways would be three obligations; what is shared is the count,
/// and each door writes its own prose.
///
/// An empty feature name owes nothing: a nudge row carries no feature when
/// its target held no claim (423871d7), so "no name" already means "counts
/// against nothing" in the store, and asking the debt about `""` must not
/// invent an answer the record cannot support.
pub(crate) fn advisor_nudge_cap_refusal(root: &Path, id: &str, feature: &str) -> MR<Option<String>> {
    if feature.is_empty() {
        return Ok(None);
    }
    let debt = crate::verbs::supervisor::feature_advisor_nudge_debt(root, feature)
        .map_err(|_: crate::verbs::drivers::Delegate| Fail::Delegate)?;
    if debt.count == 0 {
        return Ok(None);
    }
    Ok(Some(
        [
            format!(
                "{CAP_ADVISOR_NUDGE_DEBT_PREFIX} \"{feature}\" — cell \"{id}\" cannot cap: {} advisor nudge(s) with no consult and no recorded decline ({}).",
                debt.count,
                crate::verbs::drivers::js_join(&debt.ids, ", ")
            ),
            "remedy: run the advisor consult for each row above, then record what came of it with bee decisions log --tags advisor-nudge — or record a reasoned decline the same way. The decision text must NAME the row id; one decision answers one row, and a decision naming no row clears nothing.".to_string(),
            format!("next: settle the advisor-nudge debt above, then re-run the cap for {id}"),
        ]
        .join("\n"),
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GitFacts {
    pub(crate) head: String,
    pub(crate) changed_files: Vec<String>,
}

pub(crate) fn names_a_commit(commit: &str) -> bool {
    !matches!(commit.trim(), "" | "none" | "pending" | "unknown")
}

pub(crate) fn cell_git_facts(history_root: &Path, id: &str) -> Option<GitFacts> {
    Some(GitFacts {
        head: commit_with_trailer(history_root, id)?,
        changed_files: cell_commit_files(history_root, id)?,
    })
}

pub(crate) fn report_from_job(
    _job: &Value,
    result: &crate::herding::mailbox::MailboxResult,
    git: Option<GitFacts>,
    cell_verify: &str,
    proof_result: &str,
    proof_reason: Option<&str>,
) -> Result<String, String> {
    let outcome = result.summary.trim();
    if outcome.is_empty() {
        return Err("result summary is empty".to_string());
    }
    let Some(git_facts) = git else {
        return Err("cannot build report: git facts missing (git HEAD sha required)".to_string());
    };
    let commit = git_facts.head.trim();
    if commit.is_empty() {
        return Err("git HEAD sha is empty".to_string());
    }
    let files = if !result.files_changed.is_empty() {
        result.files_changed.clone()
    } else {
        git_facts.changed_files
    };
    let cell_verify = cell_verify.trim();
    if cell_verify.is_empty() {
        return Err("cell verify command is empty".to_string());
    }
    let proof_result = proof_result.trim();
    if proof_result.is_empty() {
        return Err("proof_result is empty".to_string());
    }
    let reason = match proof_reason {
        Some(r) if !r.trim().is_empty() => r.trim(),
        _ => result.proof.trim(),
    };
    if reason.is_empty() {
        return Err("worker result proof text is empty (FIX: pass --proof-reason)".to_string());
    }
    let tests = format!("{cell_verify}{PROOF_SEPARATOR}{proof_result}{PROOF_SEPARATOR}{reason}");
    let mut deviations = Vec::new();
    if let Some(dissent) = &result.dissent
        && !dissent.claim.trim().is_empty() {
            deviations.push(Value::String(dissent.claim.clone()));
        }
    let mut map = serde_json::Map::new();
    map.insert("outcome".to_string(), Value::String(outcome.to_string()));
    map.insert("commit".to_string(), Value::String(commit.to_string()));
    map.insert(
        "files".to_string(),
        Value::Array(files.into_iter().map(Value::String).collect()),
    );
    map.insert("tests".to_string(), Value::String(tests));
    map.insert("deviations".to_string(), Value::Array(deviations));
    if let Some(entries) = &result.knowledge_used {
        map.insert(
            "knowledge_used".to_string(),
            Value::Array(entries.iter().cloned().map(Value::String).collect()),
        );
    }
    if let Some(entries) = &result.principles_used {
        map.insert(
            "principles_used".to_string(),
            Value::Array(entries.iter().cloned().map(Value::String).collect()),
        );
    }
    if let Some(entries) = &result.knowledge_wrong {
        map.insert(
            "knowledge_wrong".to_string(),
            Value::Array(entries.iter().cloned().map(Value::String).collect()),
        );
    }
    let handback = &result.handback;
    if let Some(reaction) = &handback.reaction {
        map.insert("reaction".to_string(), Value::String(reaction.clone()));
    }
    for (key, items) in [
        ("skipped", &handback.skipped),
        ("unknowns", &handback.unknowns),
        ("found", &handback.found),
    ] {
        if !items.is_empty() || handback.answered.contains(&key) {
            map.insert(
                key.to_string(),
                Value::Array(items.iter().cloned().map(Value::String).collect()),
            );
        }
    }
    if let Some(stopped) = &handback.stopped {
        map.insert("stopped".to_string(), Value::String(stopped.clone()));
    }
    serde_json::to_string(&Value::Object(map)).map_err(|e| e.to_string())
}

pub(crate) fn read_job_git_facts(cwd: &Path, main_root: &Path) -> Option<GitFacts> {
    use crate::verbs::worktree::run_git;

    let head_out = run_git(cwd, &["rev-parse", "HEAD"]);
    if head_out.status != Some(0) {
        return None;
    }
    let head = head_out.stdout.as_deref().unwrap_or("").trim().to_string();
    if head.is_empty() {
        return None;
    }

    let mut changed_set = std::collections::BTreeSet::new();

    let main_head_out = run_git(main_root, &["rev-parse", "HEAD"]);
    if main_head_out.status == Some(0) {
        let main_sha = main_head_out.stdout.as_deref().unwrap_or("").trim();
        if !main_sha.is_empty() {
            let merge_base_out = run_git(cwd, &["merge-base", "HEAD", main_sha]);
            if merge_base_out.status == Some(0) {
                let base_sha = merge_base_out.stdout.as_deref().unwrap_or("").trim();
                if !base_sha.is_empty() {
                    let range = format!("{base_sha}..HEAD");
                    let diff_out = run_git(cwd, &["diff", "--name-only", &range]);
                    if diff_out.status == Some(0)
                        && let Some(stdout) = &diff_out.stdout {
                            for line in stdout.lines() {
                                let path = line.trim();
                                if !path.is_empty() {
                                    changed_set.insert(path.to_string());
                                }
                            }
                        }
                }
            }
        }
    }

    let porcelain_out = run_git(cwd, &["status", "--porcelain"]);
    if porcelain_out.status == Some(0)
        && let Some(stdout) = &porcelain_out.stdout {
            for line in stdout.lines() {
                let line = line.trim_end_matches(['\r', '\n']);
                if line.len() >= 4 {
                    let rest = &line[3..];
                    let path = match rest.split_once(" -> ") {
                        Some((_, dest)) => dest.trim(),
                        None => rest.trim(),
                    };
                    if !path.is_empty() {
                        changed_set.insert(path.to_string());
                    }
                }
            }
        }

    Some(GitFacts {
        head,
        changed_files: changed_set.into_iter().collect(),
    })
}
