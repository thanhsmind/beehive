// bee cells leader-check — record a verified leader completeness check on a
// capped cell (leader-check-door, decisions a38dc4bd and f5e3c084).
//
// WHY A VERB AND TWO DOORS:
// The leader completeness check originally shipped as instruction only (f5e3c084)
// and had no code enforcement. A leader that never compares a capped cell's
// approved requirements against actual artifacts was refused by nothing.
//
// leader-check-door gives the check teeth:
// 1. D1: The mark lives on trace.leader_check as an append-only array.
// 2. D2: Recorded through `bee cells leader-check`.
// 3. D3: The payload answers every derived requirement with an artifact,
//    and artifacts are verified: path-shaped artifacts must exist on disk,
//    and at least one answer must name a path in trace.files_changed.
// 4. D3a: Requirements are derived in order: must_haves.truths when non-empty;
//    else one per trace.files_changed entry; else exactly one free requirement.
// 5. D4: Applies to every lane and every capped cell.
// 6. D5: Grandfathered by LEADER_CHECK_DOOR_INTRODUCED_AT.
// 7. D6: Reached by two doors: bee close and bee worktree merge.
// 8. D7: Named escape: a leader-check-deferral record.

#![allow(unused_imports)]
#![allow(dead_code)]

use super::*;
use crate::jsjson;
use crate::verbs::reservations as rsv;
use crate::verbs::reservations::{FlagV, Out};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

/// The grandfather cutoff stamp (D5). A cell whose trace.capped_at is missing,
/// unparseable, or earlier than this stamp predates the door and is grandfathered.
pub(crate) const LEADER_CHECK_DOOR_INTRODUCED_AT: &str = "2026-09-21T00:00:00.000Z";

/// The cell-trace key the record appends to. An append-only array.
pub(crate) const LEADER_CHECK_TRACE_KEY: &str = "leader_check";

/// Verb name leading every refusal thrown in this module.
const VERB: &str = "recordLeaderCheck";

#[derive(Debug, Clone)]
pub(crate) struct Answer {
    pub(crate) requirement: String,
    pub(crate) artifact: String,
}

pub(crate) fn run_leader_check(flags: rsv::Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !rsv::keys_known(
        &flags,
        &["id", "verdict", "file", "session-id", "force-ownership"],
    ) {
        return None;
    }
    let id = flags.req_str("id")?.to_string();
    let verdict = flags.req_str("verdict")?.to_string();
    let file = flags.req_str("file")?.to_string();
    let (session_flag, force) = ownership_args(&flags)?;
    dispatch("cells leader-check", use_json, t0, move |ctx| {
        let raw = read_file_text(&file, "leader check payload")?;
        let payload = match parse_json_js(&raw, false) {
            JsParse::Value(v) => v,
            JsParse::NotJson => {
                return Err(Fail::Thrown(format!(
                    "{VERB}: payload file \"{file}\" is not valid JSON."
                )));
            }
        };
        let cell = record_leader_check(
            &ctx.root,
            &id,
            &verdict,
            &payload,
            session_flag.as_deref(),
            force,
        )?;
        let text = format!("Recorded leader check on {id}: {verdict}.");
        Ok(Out::Emit(cell, text, 0))
    })
}

pub(crate) fn record_leader_check(
    root: &Path,
    id: &str,
    verdict: &str,
    payload: &Value,
    session_flag: Option<&str>,
    force: bool,
) -> MR<Value> {
    let verdict = js_trim(verdict);
    if verdict != "ok" && verdict != "gap" {
        return Err(Fail::Thrown(format!(
            "{VERB}: unknown verdict \"{verdict}\" — verdict must be \"ok\" or \"gap\"."
        )));
    }

    let Value::Object(payload_map) = payload else {
        return Err(Fail::Thrown(format!(
            "{VERB}: payload must be a JSON object matching schema \"leader-check/1\"."
        )));
    };
    if payload_map.get("schema").and_then(Value::as_str) != Some("leader-check/1") {
        return Err(Fail::Thrown(format!(
            "{VERB}: cell \"{id}\" payload rejected against schema \"leader-check/1\" — schema field must be \"leader-check/1\"."
        )));
    }
    let Some(answers_arr) = payload_map.get("answers").and_then(Value::as_array) else {
        return Err(Fail::Thrown(format!(
            "{VERB}: cell \"{id}\" payload rejected against schema \"leader-check/1\" — answers field must be an array."
        )));
    };
    if verdict == "gap" && answers_arr.is_empty() {
        return Err(Fail::Thrown(format!(
            "{VERB}: cell \"{id}\" gap payload has no missing requirements — answers array is empty."
        )));
    }

    let mut answers = Vec::with_capacity(answers_arr.len());
    for ans_val in answers_arr {
        let Value::Object(ans_map) = ans_val else {
            return Err(Fail::Thrown(format!(
                "{VERB}: cell \"{id}\" payload rejected against schema \"leader-check/1\" — answer must be an object."
            )));
        };
        let req_str = ans_map
            .get("requirement")
            .and_then(Value::as_str)
            .map(js_trim)
            .unwrap_or("");
        let art_str = ans_map
            .get("artifact")
            .and_then(Value::as_str)
            .map(js_trim)
            .unwrap_or("");
        if req_str.is_empty() {
            return Err(Fail::Thrown(format!(
                "{VERB}: cell \"{id}\" payload rejected against schema \"leader-check/1\" — answer requirement must be a non-empty string."
            )));
        }
        if verdict == "ok" && art_str.is_empty() {
            return Err(Fail::Thrown(format!(
                "{VERB}: cell \"{id}\" payload rejected against schema \"leader-check/1\" — answer artifact must be a non-empty string."
            )));
        }
        answers.push(Answer {
            requirement: req_str.to_string(),
            artifact: art_str.to_string(),
        });
    }

    prescan_claim(root, id)?;
    delegate_only(load_taxonomy(root))?;
    let mut guard = acquire_named_lock(root, &format!("cells:{id}"))?;
    let saved = (|| -> MR<Value> {
        assert_not_archived(root, VERB, id)?;
        let cell = read_cell_norm(root, id)?;
        let Some(cell) = cell else {
            return Err(Fail::Thrown(format!("{VERB}: cell \"{id}\" not found.")));
        };
        let Value::Object(mut cell_map) = cell else { return Err(Fail::Delegate) };

        let status = cell_map.get("status").and_then(Value::as_str).unwrap_or("");
        if status != "capped" {
            return Err(Fail::Thrown(format!(
                "{VERB}: cell \"{id}\" status is \"{status}\" — leader-check can only be recorded on a capped cell."
            )));
        }

        // D3a derivation:
        // (1) must_haves.truths when non-empty;
        // (2) else one requirement per trace.files_changed entry;
        // (3) else exactly one free requirement.
        let truths: Vec<String> = cell_map
            .get("must_haves")
            .and_then(|m| m.get("truths"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| js_trim(s).to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let trace_obj = cell_map.get("trace");
        let files_changed: Vec<String> = trace_obj
            .and_then(|t| t.get("files_changed"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| js_trim(s).to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        if verdict == "ok" {
            if !truths.is_empty() {
                let answered: HashSet<&str> =
                    answers.iter().map(|a| a.requirement.as_str()).collect();
                let misses: Vec<&str> = truths
                    .iter()
                    .map(|s| s.as_str())
                    .filter(|t| !answered.contains(t))
                    .collect();
                if !misses.is_empty() {
                    return Err(Fail::Thrown(format!(
                        "{VERB}: cell \"{id}\" answers do not cover derived requirement(s): {}. FIX: each answers[].requirement must match the derived requirement text (truths, or files_changed when truths are empty) verbatim.",
                        misses.join(", ")
                    )));
                }
            } else if !files_changed.is_empty() {
                let answered: HashSet<&str> =
                    answers.iter().map(|a| a.requirement.as_str()).collect();
                let misses: Vec<&str> = files_changed
                    .iter()
                    .map(|s| s.as_str())
                    .filter(|f| !answered.contains(f))
                    .collect();
                if !misses.is_empty() {
                    return Err(Fail::Thrown(format!(
                        "{VERB}: cell \"{id}\" answers do not cover derived requirement(s): {}. FIX: each answers[].requirement must match the derived requirement text (truths, or files_changed when truths are empty) verbatim.",
                        misses.join(", ")
                    )));
                }
            } else {
                if answers.len() != 1 {
                    return Err(Fail::Thrown(format!(
                        "{VERB}: cell \"{id}\" has no truths or changed files — requires exactly one non-blank answer, got {}.",
                        answers.len()
                    )));
                }
            }

            let feature = cell_map.get("feature").and_then(Value::as_str);
            let history_root = commit_trailer_history_root(root, feature);
            let relative_artifact = |artifact: &str| -> String {
                let path = Path::new(artifact);
                let stripped = crate::path_identity::relative_to(path, &history_root);
                stripped
                    .as_deref()
                    .and_then(Path::to_str)
                    .map(normalize_cell_path)
                    .unwrap_or_else(|| normalize_cell_path(artifact))
            };
            for answer in &answers {
                if answer.artifact.contains('/') && !answer.artifact.chars().any(char::is_whitespace) {
                    let p = history_root.join(&answer.artifact);
                    if !p.exists() {
                        return Err(Fail::Thrown(format!(
                            "{VERB}: artifact \"{}\" does not exist on disk relative to repo root. FIX: pass a repo-relative path that exists on disk (no trailing text); if the file only exists in the feature worktree, run leader-check from that worktree.",
                            answer.artifact
                        )));
                    }
                }
            }

            if !files_changed.is_empty() {
                let names_changed_path = |candidate: &str| {
                    let artifact = relative_artifact(candidate);
                    files_changed.iter().any(|fc| normalize_cell_path(fc) == artifact)
                };
                let has_overlap = answers.iter().any(|a| {
                    let leading = a.artifact.split_whitespace().next().unwrap_or(&a.artifact);
                    names_changed_path(leading) || names_changed_path(&a.artifact)
                });
                if !has_overlap {
                    let offending = answers
                        .iter()
                        .map(|a| format!("\"{}\"", a.artifact))
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(Fail::Thrown(format!(
                        "{VERB}: cell \"{id}\" answers name no path present in trace.files_changed — offending artifact(s): {offending}. FIX: at least one answer's artifact must be a bare repo-relative path matching an entry in trace.files_changed."
                    )));
                }
            }
        }

        let commit_diff = if verdict == "ok" && !files_changed.is_empty() {
            let feature = cell_map.get("feature").and_then(Value::as_str);
            let history_root = commit_trailer_history_root(root, feature);
            Some(match cell_commit_files(&history_root, id) {
                None => "skipped: git unavailable",
                Some(paths) if paths.is_empty() => {
                    let pending = trace_obj
                        .and_then(|t| t.get("commit_pending"))
                        .and_then(Value::as_str)
                        .is_some_and(|s| !js_trim(s).is_empty());
                    if !pending {
                        return Err(Fail::Thrown(format!(
                            "{VERB}: cell \"{id}\" has no commit carrying the trailer \"{}\" in the last {COMMIT_TRAILER_WINDOW} commit(s) of {} — files_changed cannot be verified against a real diff. FIX: commit the cell's changes with trailer \"cell: {id}\", or for a trailerless commit record `bee audit log --kind leader-check-deferral --note \"<why>\"`.",
                            cell_commit_trailer(id),
                            history_root.display()
                        )));
                    }
                    "skipped: commit_pending"
                }
                Some(paths) => {
                    let untouched: Vec<String> = files_changed
                        .iter()
                        .map(|f| normalize_cell_path(f))
                        .filter(|f| !paths.iter().any(|p| path_under_root(p, f)))
                        .collect();
                    if !untouched.is_empty() {
                        return Err(Fail::Thrown(format!(
                            "{VERB}: cell \"{id}\" files_changed names path(s) the cell's commit(s) never touched: {}. FIX: list concrete commit-touched paths in files_changed (never globs), or record `bee audit log --kind leader-check-deferral --note \"<why>\"`.",
                            untouched.join(", ")
                        )));
                    }
                    "checked"
                }
            })
        } else {
            None
        };

        let mut trace = merge_trace(cell_map.get("trace"))?;
        trace = guard_claim_ownership(
            root,
            id,
            trace,
            VERB,
            session_flag,
            force,
        )?;

        let mut entry = Map::new();
        entry.insert("verdict".into(), Value::String(verdict.to_string()));
        let answers_json: Vec<Value> = answers
            .iter()
            .map(|a| {
                let mut m = Map::new();
                m.insert("requirement".into(), Value::String(a.requirement.clone()));
                m.insert("artifact".into(), Value::String(a.artifact.clone()));
                Value::Object(m)
            })
            .collect();
        entry.insert("answers".into(), Value::Array(answers_json));
        entry.insert("recorded_at".into(), Value::String(utc_now()));
        let recorded_by = resolve_session_flag_env(session_flag)
            .map(Value::String)
            .unwrap_or(Value::Null);
        entry.insert("recorded_by".into(), recorded_by);
        if let Some(commit_diff) = commit_diff {
            entry.insert("commit_diff".into(), Value::String(commit_diff.into()));
        }

        let mut existing: Vec<Value> = match trace.get(LEADER_CHECK_TRACE_KEY) {
            Some(Value::Array(a)) => a.clone(),
            _ => Vec::new(),
        };
        existing.push(Value::Object(entry));
        trace.insert(LEADER_CHECK_TRACE_KEY.into(), Value::Array(existing));

        if verdict == "gap" {
            let reopen_reason = answers
                .iter()
                .map(|a| {
                    if a.artifact.is_empty() || a.artifact == a.requirement {
                        a.requirement.clone()
                    } else {
                        format!("{}: {}", a.requirement, a.artifact)
                    }
                })
                .collect::<Vec<_>>()
                .join("; ");

            cell_map.insert("status".into(), Value::String("open".into()));
            let mut trace = release_trace(trace);
            trace.insert("blocked_reason".into(), Value::Null);
            trace.insert("dropped_reason".into(), Value::Null);
            trace.insert("reopened_at".into(), Value::String(utc_now()));
            trace.insert("reopened_reason".into(), Value::String(reopen_reason));
            cell_map.insert("trace".into(), Value::Object(trace));
            let value = Value::Object(cell_map);
            write_cell(root, &value)?;
            clear_merge_ready_for(root, &value);
            Ok(value)
        } else {
            cell_map.insert("trace".into(), Value::Object(trace));
            let value = Value::Object(cell_map);
            write_cell(root, &value)?;
            Ok(value)
        }
    })();
    guard.release();
    saved
}

/// Every commit in the last `COMMIT_TRAILER_WINDOW` commits of `cwd`'s HEAD
/// whose body carries the exact `cell: <id>` trailer line. None when git cannot
/// answer (no repo, no commits, spawn failure); Some(empty) when no commit
/// carries the trailer.
pub(crate) fn cell_commits(cwd: &Path, id: &str) -> Option<Vec<String>> {
    let window = COMMIT_TRAILER_WINDOW.to_string();
    let out = crate::verbs::worktree::run_git(cwd, &["log", "-n", &window, "--format=%H%n%B%x00"]);
    if out.status != Some(0) {
        return None;
    }
    let trailer = cell_commit_trailer(id);
    let mut commits: Vec<String> = Vec::new();
    for record in out.stdout.unwrap_or_default().split('\u{0}') {
        let mut lines = record.trim_start_matches('\n').lines();
        let Some(hash) = lines.next().map(js_trim).filter(|h| !h.is_empty()) else { continue };
        if lines.any(|line| js_trim(line) == trailer) {
            commits.push(hash.to_string());
        }
    }
    Some(commits)
}

/// The union of paths changed by the commits of [`cell_commits`], each
/// normalized. None also when git cannot list one of them.
pub(crate) fn cell_commit_files(cwd: &Path, id: &str) -> Option<Vec<String>> {
    let mut files: Vec<String> = Vec::new();
    for hash in cell_commits(cwd, id)? {
        let show = crate::verbs::worktree::run_git(cwd, &["show", "--name-only", "--no-renames", "--format=", &hash]);
        if show.status != Some(0) {
            return None;
        }
        for path in show.stdout.unwrap_or_default().lines().map(normalize_cell_path) {
            if !path.is_empty() && !files.contains(&path) {
                files.push(path);
            }
        }
    }
    Some(files)
}

/// D6: The single debt scan for the leader-check obligation, shared by both
/// `bee close` and `bee worktree merge`.
pub(crate) fn feature_leader_check_debt(
    root: &Path,
    feature: &str,
) -> Result<crate::verbs::drivers::DebtSummary, crate::verbs::drivers::Delegate> {
    let cutoff = crate::verbs::drivers::date_parse(Some(&Value::String(
        LEADER_CHECK_DOOR_INTRODUCED_AT.to_string(),
    )));
    let mut ids = Vec::new();
    for cell in crate::verbs::drivers::list_cells_including_archive(root, feature, Some("capped"))? {
        let trace = cell.get("trace").and_then(Value::as_object);
        let capped_at = crate::verbs::drivers::date_parse(
            trace.and_then(|t| t.get("capped_at")),
        );
        if !(capped_at.is_finite() && capped_at >= cutoff) {
            continue; // pre-door or no capped_at: grandfathered
        }
        let is_ok = trace
            .and_then(|t| t.get(LEADER_CHECK_TRACE_KEY))
            .and_then(Value::as_array)
            .and_then(|a| a.last())
            .and_then(|e| e.get("verdict"))
            .and_then(Value::as_str)
            == Some("ok");
        if !is_ok
            && let Some(id) = cell.get("id") {
                ids.push(id.clone());
            }
    }
    Ok(crate::verbs::drivers::DebtSummary { count: ids.len(), ids })
}

pub(crate) fn has_leader_check_deferral_decision(
    root: &Path,
    feature: &str,
) -> Result<bool, crate::verbs::drivers::Delegate> {
    Ok(crate::verbs::drivers::deferral_reason(root, "leader-check-deferral", feature)?.is_some())
}
