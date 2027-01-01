use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Expectation {
    BranchMerged { branch: String },
    BranchMergedIfCreated { branch: String },
}

impl Expectation {
    pub fn branch(&self) -> &str {
        match self {
            Expectation::BranchMerged { branch } | Expectation::BranchMergedIfCreated { branch } => {
                branch
            }
        }
    }

    pub fn unmet_with(&self, merged: Option<bool>) -> bool {
        match self {
            Expectation::BranchMerged { .. } => merged != Some(true),
            Expectation::BranchMergedIfCreated { .. } => merged == Some(false),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowUp {
    pub run_id: String,
    pub request_id: String,
    pub sent_at: String,
    pub reason: String,
    #[serde(default)]
    pub parent_status: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LedgerStatus {
    Open,
    Met,
    NeedsOwner,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoffLedgerRow {
    pub request_id: String,
    pub run_id: String,
    pub project_id: String,
    pub session_id: String,
    pub feature: String,
    pub sent_at: String,
    pub task_file: String,
    pub task_text: String,
    pub expects: Vec<Expectation>,
    pub follow_ups: Vec<FollowUp>,
    pub status: LedgerStatus,
}

pub fn ledger_dir(main_root: &Path) -> PathBuf {
    main_root.join(".bee").join("handoffs")
}

pub fn write_row(main_root: &Path, row: &HandoffLedgerRow) -> std::io::Result<PathBuf> {
    let path = ledger_dir(main_root).join(format!("{}.json", row.request_id));
    let value = serde_json::to_value(row)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    crate::fsutil::write_json_atomic(&path, &value)?;
    Ok(path)
}

pub fn read_open_rows(main_root: &Path) -> Vec<HandoffLedgerRow> {
    let dir = ledger_dir(main_root);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(row) = serde_json::from_str::<HandoffLedgerRow>(&raw) else {
            continue;
        };
        if row.status == LedgerStatus::Open {
            rows.push(row);
        }
    }
    rows.sort_by(|a, b| a.sent_at.cmp(&b.sent_at).then_with(|| a.request_id.cmp(&b.request_id)));
    rows
}

pub fn branch_merged(main_root: &Path, branch: &str) -> Option<bool> {
    let b = branch.trim();
    if b.is_empty() {
        return None;
    }
    let exists = Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", b])
        .current_dir(main_root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    if !exists.success() {
        return bee_merged(main_root, b).then_some(true);
    }
    let out = Command::new("git")
        .args(["merge-base", "--is-ancestor", b, "main"])
        .current_dir(main_root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    match out.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

fn bee_merged(main_root: &Path, branch: &str) -> bool {
    let needle = format!("(branch {branch}) via bee worktree merge");
    let grep = format!("--grep={needle}");
    let out = crate::verbs::worktree::run_git(
        main_root,
        &["log", "main", "--first-parent", "--merges", "--fixed-strings", &grep, "--format=%s", "--"],
    );
    out.status == Some(0) && out.stdout.unwrap_or_default().lines().any(|subject| subject.contains(&needle))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum CheckOutcome {
    Pending,
    Unmet { unmet: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub request_id: String,
    pub run_id: String,
    pub status: String,
    #[serde(skip)]
    pub feature: String,
    #[serde(flatten)]
    pub outcome: CheckOutcome,
}

pub fn format_report_line(r: &CheckReport) -> String {
    let detail = match &r.outcome {
        CheckOutcome::Pending => "pending".to_string(),
        CheckOutcome::Unmet { unmet } => format!("unmet: {}", unmet.join(", ")),
    };
    format!("[handoff_check] {} run {}: {detail}", r.request_id, r.run_id)
}

pub fn check_all(main_root: &Path) -> Vec<CheckReport> {
    read_open_rows(main_root)
        .into_iter()
        .map(|row| {
            let unmet: Vec<String> = row
                .expects
                .iter()
                .filter(|exp| exp.unmet_with(branch_merged(main_root, exp.branch())))
                .map(|exp| exp.branch().to_string())
                .collect();
            let outcome = if unmet.is_empty() {
                CheckOutcome::Pending
            } else {
                CheckOutcome::Unmet { unmet }
            };
            CheckReport {
                request_id: row.request_id,
                run_id: row.run_id,
                status: "unknown".to_string(),
                feature: row.feature,
                outcome,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, args: &[&str]) {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
        all.extend_from_slice(args);
        let out = crate::verbs::worktree::run_git(root, &all);
        assert_eq!(out.status, Some(0), "git {args:?}: {:?}", out.stderr);
    }

    fn merged_and_deleted(root: &Path, branch: &str, subject: &str) {
        git(root, &["checkout", "-q", "-b", branch]);
        git(root, &["commit", "-q", "--allow-empty", "-m", "work"]);
        git(root, &["checkout", "-q", "main"]);
        git(root, &["merge", "-q", "--no-ff", "-m", subject, branch]);
        git(root, &["branch", "-q", "-d", branch]);
    }

    #[test]
    fn a_gone_branch_is_merged_only_when_main_holds_its_bee_merge() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        git(root, &["commit", "-q", "--allow-empty", "-m", "one"]);
        merged_and_deleted(root, "wt/done", "Merge worktree x (branch wt/done) via bee worktree merge");
        merged_and_deleted(root, "wt/hand", "Merge branch wt/hand");
        assert_eq!(branch_merged(root, "wt/done"), Some(true));
        assert_eq!(branch_merged(root, "wt/hand"), None);
        assert_eq!(branch_merged(root, "wt/don"), None);
    }
}
