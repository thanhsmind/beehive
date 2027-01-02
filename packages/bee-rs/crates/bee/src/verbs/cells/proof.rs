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
    pub(crate) reasons: Vec<String>,
    pub(crate) unread: Vec<String>,
    pub(crate) unaccepted: Vec<String>,
    pub(crate) unnamed: Option<String>,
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
        if !self.reasons.is_empty() {
            parts.push(self.reasons.join("; "));
        }
        if !self.unread.is_empty() {
            parts.push(format!(
                "{} check cell(s) changed a file that no other reader checked ({}). FIX: cap a role test or review cell that depends on the named cell and changes no such file",
                self.unread.len(),
                self.unread.join(", ")
            ));
        }
        if !self.unaccepted.is_empty() {
            parts.push(format!(
                "{} cell(s) have no agreed acceptance pass for their present content: {}",
                self.unaccepted.len(),
                self.unaccepted.join(", ")
            ));
        }
        if let Some(path) = &self.unnamed {
            parts.push(format!("the final diff changes the protected path {path}, which no capped product cell names"));
        }
        parts.join("; ")
    }

    pub(crate) fn remedy(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if !self.bad_ids.is_empty() {
            parts.push("re-cap each cell with no valid proof line with \"<command> — <result> — <scope reason>\" (bee cells finish --id <id> --report '{...}')");
        }
        if !self.unpaired.is_empty() {
            parts.push("cap a separate role test cell that depends on each cell that has none");
        }
        if !self.unread.is_empty() {
            parts.push("cap a role test or review cell that depends on the named check cell and changes no such file");
        }
        if !self.unaccepted.is_empty() {
            parts.push("record a PASS of the check cell on the present commit (bee cells judge-record --commit <sha>); for a disputed pass the Leader rules first (bee cells acceptance --id <id>)");
        }
        if self.unnamed.is_some() {
            parts.push("name the file in a cell that has a check cell: cap a code cell that lists it and a role test cell that depends on that cell");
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
    feature: String,
    worktree: Option<std::path::PathBuf>,
    evidence: std::cell::OnceCell<super::Evidence>,
    namings: std::cell::OnceCell<Vec<(String, bool, Vec<String>)>>,
}

impl TesterTerms {
    pub(crate) fn with_worktree(self) -> Self {
        Self { has_worktree: true, ..self }
    }

    fn evidence(&self) -> &super::Evidence {
        self.evidence.get_or_init(|| super::collect_evidence(&self.root, &self.feature, self.worktree.as_deref()))
    }

    fn acceptance_gap(&self, cell: &Value, cells: &[Value]) -> Option<String> {
        let ids: Vec<&str> = cells.iter().filter_map(|c| c.get("id").and_then(Value::as_str)).collect();
        let namings = || {
            self.namings
                .get_or_init(|| {
                    cells
                        .iter()
                        .filter(|c| c.get("status").and_then(Value::as_str) != Some("dropped"))
                        .filter_map(|c| {
                            let id = c.get("id").and_then(Value::as_str)?.to_string();
                            let capped = c.get("status").and_then(Value::as_str) == Some("capped");
                            Some((id, capped, self.evidence().cell_files(c).ok()?))
                        })
                        .collect()
                })
                .iter()
                .map(|(cell, capped, files)| super::Naming { cell: cell.clone(), capped: *capped, files: files.clone() })
                .collect()
        };
        super::acceptance_gap(&self.root, cell, self.worktree.as_deref(), self.evidence().cell_files(cell), &ids, namings)
    }

    pub(crate) fn merge_door_would_hold(&self, cell: &Value) -> bool {
        merge_door_holds(cell, self)
    }

    pub(crate) fn owed(&self, cell: &Value) -> Option<Owed> {
        if !has_check_rule(cell) {
            return needs_tester(cell, self).then_some(Owed::LabelRule);
        }
        if cell.get("role").and_then(Value::as_str) == Some("test") {
            return None;
        }
        super::decide(&self.evidence().facts(cell, merge_door_holds(cell, self))).map(Owed::Risk)
    }
}

pub(crate) enum Owed {
    LabelRule,
    Risk(super::Why),
}

impl Owed {
    pub(crate) fn may_clear_at_the_door(&self) -> bool {
        match self {
            Owed::LabelRule => true,
            Owed::Risk(why) => why.decided_by_the_diff(),
        }
    }

    pub(crate) fn is_light(&self, cell: &Value) -> bool {
        cell.get("lane").and_then(Value::as_str).is_some_and(|lane| !lane_owes_tester(lane))
    }

    pub(crate) fn reason(&self) -> String {
        match self {
            Owed::LabelRule => "its lane asks for one".to_string(),
            Owed::Risk(why) => why.text(),
        }
    }
}

fn has_check_rule(cell: &Value) -> bool {
    cell.get(super::CHECK_RULE_KEY).is_some_and(|rule| !rule.is_null())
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
    let granted = crate::verbs::status_full::find_granted_worktree_for_feature(root, feature);
    terms_for(root, feature, granted.map(|(_, path)| std::path::PathBuf::from(path)))
}

fn terms_for(root: &Path, feature: &str, worktree: Option<std::path::PathBuf>) -> TesterTerms {
    let lanes = super::rigor_floor::feature_lanes(root, feature);
    TesterTerms {
        root: root.to_path_buf(),
        feature_owes: lanes.is_empty() || lanes.iter().any(|lane| lane_owes_tester(lane)),
        has_worktree: worktree.is_some(),
        feature: feature.to_string(),
        worktree,
        evidence: std::cell::OnceCell::new(),
        namings: std::cell::OnceCell::new(),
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

fn has_independent_reader(cells: &[Value], id: &str, changed: impl Fn(&Value) -> bool) -> bool {
    cells.iter().any(|c| {
        matches!(c.get("role").and_then(Value::as_str), Some("test" | "review"))
            && c.get("status").and_then(Value::as_str) == Some("capped")
            && c.get("deps").and_then(Value::as_array).is_some_and(|d| d.iter().any(|x| x.as_str() == Some(id)))
            && !changed(c)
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
    proof_check(root, feature, tester_terms(root, feature))
}

pub(crate) fn feature_proof_check_at(
    root: &Path,
    feature: &str,
    worktree: &Path,
) -> Result<ProofCheck, crate::verbs::drivers::Delegate> {
    proof_check(root, feature, terms_for(root, feature, Some(worktree.to_path_buf())))
}

fn proof_check(
    root: &Path,
    feature: &str,
    terms: TesterTerms,
) -> Result<ProofCheck, crate::verbs::drivers::Delegate> {
    let mut bad_ids: Vec<String> = Vec::new();
    let mut commits: Vec<(String, String)> = Vec::new();
    let mut patch_ids: Vec<(String, String)> = Vec::new();
    let mut unrecorded: Vec<(String, String)> = Vec::new();
    let mut proven_count = 0usize;
    let mut legacy_count = 0usize;
    let mut unpaired: Vec<String> = Vec::new();
    let mut reasons: Vec<String> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut unaccepted: Vec<String> = Vec::new();
    let all = crate::verbs::drivers::list_cells_including_archive(root, feature, None)?;
    let independently_read = |id: &str| has_independent_reader(&all, id, |reader| terms.evidence().changed_code(reader));
    for cell in all.iter().filter(|c| c.get("status").and_then(Value::as_str) == Some("capped")) {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
        match terms.owed(cell) {
            Some(owed) if !has_dependent_with_role_test(&all, id, true) => {
                unpaired.push(id.to_string());
                if let Owed::Risk(why) = owed {
                    reasons.push(format!("{id} needs it because {}; add a role test cell with deps [\"{id}\"]", why.text()));
                }
            }
            Some(Owed::Risk(_)) => {
                if let Some(gap) = terms.acceptance_gap(cell, &all) {
                    unaccepted.push(format!("{id} ({gap})"));
                }
            }
            _ => {}
        }
        if has_check_rule(cell)
            && cell.get("role").and_then(Value::as_str) == Some("test")
            && terms.evidence().changed_code(cell)
            && !independently_read(id)
        {
            unread.push(id.to_string());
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
    let uncapped = all
        .iter()
        .filter(|c| !matches!(c.get("status").and_then(Value::as_str), Some("capped" | "dropped")));
    for cell in uncapped {
        if let Some(gap) = super::unsettled_pass(cell) {
            let id = cell.get("id").and_then(Value::as_str).unwrap_or("");
            unaccepted.push(format!("{id} ({gap})"));
        }
    }
    let unnamed = all.iter().any(has_check_rule).then(|| {
        let named = all
            .iter()
            .filter(|c| c.get("status").and_then(Value::as_str) == Some("capped"))
            .filter_map(|c| match c.get("role").and_then(Value::as_str) {
                Some("test" | "review") => independently_read(c.get("id").and_then(Value::as_str).unwrap_or(""))
                    .then(|| terms.evidence().own_changes(c)),
                _ => terms.evidence().cell_files(c).ok(),
            })
            .flatten()
            .collect();
        terms.evidence().unnamed_protected(&named)
    }).flatten();
    let blocking = !bad_ids.is_empty()
        || !unpaired.is_empty()
        || !unread.is_empty()
        || !unaccepted.is_empty()
        || unnamed.is_some();
    Ok(ProofCheck { blocking, bad_ids, unpaired, reasons, unread, unaccepted, unnamed, proven_count, legacy_count, commits, patch_ids, unrecorded })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::test_inputs::tests::{git, repo, write};
    use serde_json::json;

    #[test]
    fn acceptance_counts_only_a_capped_cell_as_naming_a_changed_path() {
        let dir = repo(&[("src/a.rs", "one"), (".gitignore", ".bee/\n")]);
        let root = dir.path();
        let outside = tempfile::tempdir().unwrap();
        let tree = outside.path().join("wt");
        git(root, &["worktree", "add", "-q", "-b", "wt", tree.to_str().unwrap()]);
        let agreed = git(&tree, &["rev-parse", "HEAD"]);
        let cell = json!({"id": "p", "feature": "f", "status": "capped", "files": ["src/a.rs"], "trace": {"acceptance":
            {"schema": "acceptance/1", "passes": [{"pass": 1, "check_cell": "t", "opened_at": "now", "reason": null,
                "state": "agreed", "rounds": 0, "dispute": null, "ruling": null, "evaluations": [{"key": "k",
                "commit": agreed, "verdict": "PASS", "counted": false, "new_evidence": null, "reply": null,
                "recorded_at": "now"}]}]}}});
        write(&tree, "src/hooks/write_guard.rs", "changed after the PASS");
        git(&tree, &["add", "-A"]);
        git(&tree, &["commit", "-qm", "guard\n\ncell: o"]);
        let gap = |status: &str| {
            let other = json!({"id": "o", "feature": "f", "status": status, "files": ["src/hooks/write_guard.rs"]});
            terms_for(root, "f", Some(tree.clone())).acceptance_gap(&cell, &[cell.clone(), other])
        };
        for status in ["open", "claimed", "blocked"] {
            assert!(gap(status).is_some_and(|why| why.contains("src/hooks/write_guard.rs") && why.contains("only cell o names it")), "{status}");
        }
        assert_eq!(gap("capped"), None);
        assert!(gap("dropped").is_some_and(|why| why.contains("no cell of the feature names it")));
    }
}
