// D7/D8 (docs/history/test-doctrine/CONTEXT.md) — the shared proof-check
// helper the boundary doors (`bee close`, and `bee worktree merge` in its
// own cell) read instead of spawning `commands.test` themselves. td-1
// (finish_support.rs `parse_report_flag`/`parse_tests_proof`) already made
// every NEW cap's `trace.report.tests` a validated D8 proof string; this
// module is the read side — it walks a feature's capped cells (including
// its archive, dda-1's own "a closed feature's cells still count" posture)
// and classifies each one:
//   - no `trace.report` at all: a legacy cap, from before `--report` was
//     required — passes ungated, never refused, so a pre-contract feature
//     can still close.
//   - `trace.report.tests` a well-formed D8 proof string: proven — the cap
//     already carries what the boundary needs.
//   - anything else with a `trace.report` present (missing `tests`, an
//     empty string, one that fails `parse_tests_proof`): a cap that CLAIMS
//     the D8 contract but does not actually carry a valid proof line — this
//     is the one shape the door refuses, naming the cell so a cold reader
//     knows exactly which cap to redo.
//
// This module owns only the READ + classify step. Every door built on top
// of it (close.rs today) decides its own wording, headline, and command —
// same split `scribing_debt`/`judge_debt` (drivers/close.rs) already use:
// a `{count, ids}`-shaped summary in, door prose out.

use super::*;
use serde_json::Value;
use std::path::Path;

/// One feature's proof-check verdict: `blocking` is true the moment even
/// one capped cell carries a `trace.report` with no valid proof line —
/// `bad_ids` names every such cell (never just the first) so a refusal
/// lists the whole remedy set in one pass. `proven_count`/`legacy_count`
/// are display-only tallies for the door's own "GREEN" wording.
pub(crate) struct ProofCheck {
    pub(crate) blocking: bool,
    pub(crate) bad_ids: Vec<String>,
    pub(crate) proven_count: usize,
    pub(crate) legacy_count: usize,
    /// D4 (docs/history/proof-strength-and-expiry/CONTEXT.md): `(cell id,
    /// the commit that cap's report recorded)` for every PROVEN cap that
    /// recorded a real one. Read exactly the way `handlers_close.rs` reads
    /// the same key — the `"none"` sentinel (and an empty string) is dropped
    /// HERE, so a cap that never recorded a commit is absent rather than
    /// carrying an uncomparable value that a caller could measure as stale.
    /// Store data only: whether a commit is old is a git question the caller
    /// answers.
    pub(crate) commits: Vec<(String, String)>,
    pub(crate) patch_ids: Vec<(String, String)>,
    pub(crate) unrecorded: Vec<(String, String)>,
    pub(crate) unpaired: Vec<String>,
}

impl ProofCheck {
    pub(crate) fn debt_summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.bad_ids.is_empty() {
            parts.push(format!(
                "{} capped cell(s) carry a report with no valid proof line ({})",
                self.bad_ids.len(),
                self.bad_ids.join(", ")
            ));
        }
        if !self.unpaired.is_empty() {
            parts.push(format!(
                "{} stamped cell(s) have no capped dependent tester or checker on the test role ({})",
                self.unpaired.len(),
                self.unpaired.join(", ")
            ));
        }
        parts.join("; ")
    }
}

fn cell_files(cell: &Value) -> Vec<&str> {
    cell.get("files").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

pub(crate) fn is_docs_path(path: &str) -> bool {
    path.ends_with(".md") || path.starts_with("docs/")
}

pub(crate) fn touches_code(cell: &Value) -> bool {
    let files = cell_files(cell);
    !files.is_empty() && !files.iter().all(|f| is_docs_path(f))
}

pub(crate) fn lane_owes_tester(lane: &str) -> bool {
    !matches!(lane, "tiny" | "small" | "docs" | "spike")
}

pub(crate) fn needs_merge_door(cell: &Value) -> bool {
    cell.get("lane").and_then(Value::as_str).is_some_and(|lane| !lane_owes_tester(lane)) && touches_code(cell)
}

pub(crate) struct TesterTerms {
    root: std::path::PathBuf,
    feature_owes: bool,
    has_worktree: bool,
}

impl TesterTerms {
    pub(crate) fn with_worktree(self) -> Self {
        Self { has_worktree: true, ..self }
    }
}

fn landed_through_merge_door(root: &Path, commit: &str) -> bool {
    let merges = crate::verbs::worktree::run_git(root, &[
        "log", "--ancestry-path", "--merges", "--reverse", "--format=%H", "--fixed-strings",
        "--grep=via bee worktree merge", &format!("{commit}..HEAD"),
    ]);
    let Some(merge) = merges.stdout.as_deref().filter(|_| merges.status == Some(0)).and_then(|out| out.lines().next()) else {
        return false;
    };
    crate::verbs::worktree::run_git(root, &["merge-base", "--is-ancestor", commit, &format!("{merge}^1")]).status == Some(1)
}

pub(crate) fn tester_terms(root: &Path, feature: &str) -> TesterTerms {
    let lanes = super::rigor_floor::feature_lanes(root, feature);
    TesterTerms {
        root: root.to_path_buf(),
        feature_owes: lanes.is_empty() || lanes.iter().any(|lane| lane_owes_tester(lane)),
        has_worktree: crate::verbs::status_full::find_granted_worktree_for_feature(root, feature).is_some(),
    }
}

fn proof_files(cell: &Value) -> Vec<String> {
    let recorded: Vec<String> = cell
        .get("trace")
        .and_then(|t| t.get("files_changed"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if recorded.is_empty() {
        return cell_files(cell).into_iter().map(str::to_string).collect();
    }
    recorded
}

fn merge_door_holds(cell: &Value, terms: &TesterTerms) -> bool {
    let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
    crate::verbs::worktree::merge_asks_test_record(&terms.root, &proof_files(cell))
        && match super::finish_support::commit_with_trailer(&terms.root, id) {
            Some(commit) => landed_through_merge_door(&terms.root, &commit),
            None => terms.has_worktree,
        }
}

pub(crate) fn needs_tester(cell: &Value, terms: &TesterTerms) -> bool {
    let lane = cell.get("lane").and_then(Value::as_str).unwrap_or("");
    cell.get("tester_rule").and_then(Value::as_bool) == Some(true)
        && cell.get("role").and_then(Value::as_str) != Some("test")
        && !cell_files(cell).is_empty()
        && (terms.feature_owes || lane_owes_tester(lane) || (needs_merge_door(cell) && !merge_door_holds(cell, terms)))
}

pub(crate) fn has_dependent_with_role_test(cells: &[Value], id: &str, capped_only: bool) -> bool {
    cells.iter().any(|c| {
        c.get("role").and_then(Value::as_str) == Some("test")
            && (!capped_only || c.get("status").and_then(Value::as_str) == Some("capped"))
            && c.get("deps").and_then(Value::as_array).is_some_and(|d| d.iter().any(|x| x.as_str() == Some(id)))
    })
}

/// The D8 proof-check itself: every `status: "capped"` cell for `feature`
/// (live store + archive — `list_cells_including_archive`, the same
/// archive-inclusive read `scribing_debt`/`judge_debt` already use, so an
/// auto-archived cell still counts) is classified per the module doc above.
/// `Err(Delegate)` only ever comes from the underlying store read (a JS-
/// exotic shape this port cannot carry) — never from a proof-string
/// classification, which always has a definite answer.
pub(crate) fn feature_proof_check(
    root: &Path,
    feature: &str,
) -> Result<ProofCheck, crate::verbs::drivers::Delegate> {
    let mut bad_ids: Vec<String> = Vec::new();
    let mut commits: Vec<(String, String)> = Vec::new();
    let mut patch_ids: Vec<(String, String)> = Vec::new();
    let mut unrecorded: Vec<(String, String)> = Vec::new();
    let mut proven_count = 0usize;
    let mut legacy_count = 0usize;
    let mut unpaired: Vec<String> = Vec::new();
    let all = crate::verbs::drivers::list_cells_including_archive(root, feature, None)?;
    let terms = tester_terms(root, feature);
    for cell in all.iter().filter(|c| c.get("status").and_then(Value::as_str) == Some("capped")) {
        if needs_tester(cell, &terms) {
            let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
            if !has_dependent_with_role_test(&all, id, true) {
                unpaired.push(id.to_string());
            }
        }
        let report = cell.get("trace").and_then(|t| t.get("report"));
        let Some(report) = report else {
            legacy_count += 1;
            continue;
        };
        let valid = matches!(report.get("tests"), Some(Value::String(s)) if parse_tests_proof(s).is_some());
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        if valid {
            proven_count += 1;
            let commit = report
                .get("commit")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if !id.is_empty() && super::finish_support::names_a_commit(&commit) {
                if let Some(pid) = report.get("patch_id").and_then(Value::as_str).filter(|p| !p.is_empty()) {
                    patch_ids.push((id.clone(), pid.to_string()));
                }
                commits.push((id, commit));
            } else if !id.is_empty() && matches!(commit.as_str(), "pending" | "unknown") {
                unrecorded.push((id, commit));
            }
            continue;
        }
        if !id.is_empty() {
            bad_ids.push(id);
        }
    }
    let blocking = !bad_ids.is_empty() || !unpaired.is_empty();
    Ok(ProofCheck { blocking, bad_ids, unpaired, proven_count, legacy_count, commits, patch_ids, unrecorded })
}
