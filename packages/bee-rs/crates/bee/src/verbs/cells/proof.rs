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
    /// Store data only: whether a commit is old is a git question, and this
    /// module runs no git.
    pub(crate) commits: Vec<(String, String)>,
    pub(crate) patch_ids: Vec<(String, String)>,
    pub(crate) unpaired: Vec<String>,
    pub(crate) false_records: Vec<(String, NamedFault)>,
}

impl ProofCheck {
    pub(crate) fn lacks_proof_line(&self) -> bool {
        !self.bad_ids.is_empty() || !self.unpaired.is_empty()
    }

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
        if !self.false_records.is_empty() {
            let named: Vec<String> = self.false_records.iter().map(|(id, named)| format!("{id}: {}. {}", named.said(), named.redo(id))).collect();
            parts.push(format!("{} capped cell(s) name a record that does not show green ({})", self.false_records.len(), named.join(" | ")));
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

pub(crate) fn needs_tester(cell: &Value) -> bool {
    cell.get("tester_rule").and_then(Value::as_bool) == Some(true)
        && cell.get("role").and_then(Value::as_str) != Some("test")
        && !cell_files(cell).is_empty()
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
    let mut proven_count = 0usize;
    let mut legacy_count = 0usize;
    let mut unpaired: Vec<String> = Vec::new();
    let mut false_records: Vec<(String, NamedFault)> = Vec::new();
    let all = crate::verbs::drivers::list_cells_including_archive(root, feature, None)?;
    let bases = evidence_bases(root, Some(feature));
    for cell in all.iter().filter(|c| c.get("status").and_then(Value::as_str) == Some("capped")) {
        if needs_tester(cell) {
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
            if let Some(named) = named_faults(&bases, cell).into_iter().find(|named| !named.gone()) {
                false_records.push((id, named));
                continue;
            }
            proven_count += 1;
            let commit = report
                .get("commit")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if !id.is_empty() && !commit.is_empty() && commit != "none" {
                if let Some(pid) = report.get("patch_id").and_then(Value::as_str).filter(|p| !p.is_empty()) {
                    patch_ids.push((id.clone(), pid.to_string()));
                }
                commits.push((id, commit));
            }
            continue;
        }
        if !id.is_empty() {
            bad_ids.push(id);
        }
    }
    let blocking = !bad_ids.is_empty() || !unpaired.is_empty() || !false_records.is_empty();
    Ok(ProofCheck { blocking, bad_ids, unpaired, proven_count, legacy_count, commits, patch_ids, false_records })
}
