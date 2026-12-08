use crate::verbs::handoff_door::{parse_dispatch_run_id, stderr_tail, HandoffDoor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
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

#[allow(dead_code)]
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
        return None;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckVerdict {
    Pending,
    Met,
    FollowUp { unmet: Vec<String> },
    NeedsOwner { unmet: Vec<String>, lost_chain: bool },
    WaitingOnOwner { unmet: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum CheckOutcome {
    Pending,
    Met,
    FollowUpSent { new_run_id: String, unmet: Vec<String> },
    NeedsOwner { unmet: Vec<String>, lost_chain: bool },
    WaitingOnOwner { unmet: Vec<String> },
    NoDoor { unmet: Vec<String> },
    ReportOnly { unmet: Vec<String> },
    DispatchFailed { error: String, unmet: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckReport {
    pub request_id: String,
    pub run_id: String,
    pub status: String,
    #[serde(flatten)]
    pub outcome: CheckOutcome,
}

pub fn decide(
    row: &HandoffLedgerRow,
    run_status: &str,
    merged: &dyn Fn(&str) -> Option<bool>,
    uat_merge_stop: bool,
) -> CheckVerdict {
    let norm = run_status.trim().to_ascii_lowercase();
    if norm != "done" && norm != "lost" {
        return CheckVerdict::Pending;
    }
    let mut unmet = Vec::new();
    for exp in &row.expects {
        if exp.unmet_with(merged(exp.branch())) {
            unmet.push(exp.branch().to_string());
        }
    }
    let lost_chain = norm == "lost"
        && row
            .follow_ups
            .last()
            .is_some_and(|f| f.parent_status.as_deref() == Some("lost"));
    if unmet.is_empty() {
        CheckVerdict::Met
    } else if uat_merge_stop || task_holds_merge_for_owner(&row.task_text) {
        CheckVerdict::WaitingOnOwner { unmet }
    } else if lost_chain || row.follow_ups.len() >= 3 {
        CheckVerdict::NeedsOwner { unmet, lost_chain }
    } else {
        CheckVerdict::FollowUp { unmet }
    }
}

const OWNER_APPROVAL_PHRASES: [&str; 8] = [
    "owner's ok",
    "owner's okay",
    "owner's approval",
    "owner's go",
    "owner's say-so",
    "owner approves",
    "owner approval",
    "owner ok",
];

fn task_holds_merge_for_owner(task_text: &str) -> bool {
    let text = task_text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    text.split(['.', ';', '\n']).any(|sentence| {
        sentence.contains("merge")
            && OWNER_APPROVAL_PHRASES.iter().any(|p| sentence.contains(p))
    })
}

#[derive(Debug, Clone, Default)]
pub struct RunInfo {
    pub status: String,
    pub task_text: String,
}

pub fn read_run_info(binary: &Path, run_id: &str) -> Option<RunInfo> {
    let out = Command::new(binary)
        .args(["runs", "show", run_id])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let doc: Value = serde_json::from_slice(&out.stdout).ok()?;
    let row = doc
        .get("runs")
        .and_then(Value::as_array)
        .and_then(|a| a.first())?;
    let status = row
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let task_text = row
        .get("task")
        .and_then(Value::as_str)
        .or_else(|| doc.get("task").and_then(Value::as_str))
        .unwrap_or("")
        .trim()
        .to_string();
    Some(RunInfo { status, task_text })
}

pub fn format_report_line(r: &CheckReport) -> String {
    let detail = match &r.outcome {
        CheckOutcome::Pending => "pending".to_string(),
        CheckOutcome::Met => "met".to_string(),
        CheckOutcome::FollowUpSent { new_run_id, .. } => {
            format!("follow-up sent run {new_run_id}")
        }
        CheckOutcome::NeedsOwner { unmet, lost_chain } => {
            if *lost_chain {
                format!(
                    "needs-owner: follow-up run {} of a lost run also ended lost; unmet: {}",
                    r.run_id,
                    unmet.join(", ")
                )
            } else if r.status.trim().eq_ignore_ascii_case("lost") {
                format!(
                    "needs-owner: 3 follow-ups did not merge; unmet: {}",
                    unmet.join(", ")
                )
            } else {
                format!("needs-owner: {}", unmet.join(", "))
            }
        }
        CheckOutcome::WaitingOnOwner { unmet } => unmet
            .iter()
            .map(|b| format!("waiting on owner: branch {b} waits for the owner's merge approval"))
            .collect::<Vec<_>>()
            .join("; "),
        CheckOutcome::NoDoor { unmet } => format!("no door: {}", unmet.join(", ")),
        CheckOutcome::ReportOnly { unmet } => {
            format!("unmet (no-dispatch): {}", unmet.join(", "))
        }
        CheckOutcome::DispatchFailed { error, .. } => format!("dispatch failed: {error}"),
    };
    format!("[handoff_check] {} run {}: {detail}", r.request_id, r.run_id, )
}

pub fn check_all(main_root: &Path, door: &HandoffDoor, dispatch: bool) -> Vec<CheckReport> {
    let rows = read_open_rows(main_root);
    if rows.is_empty() {
        return Vec::new();
    }
    let mut reports = Vec::with_capacity(rows.len());
    for mut row in rows {
        let checked_run = row.run_id.clone();
        let HandoffDoor::Present { binary, project_id } = door else {
            let mut unmet = Vec::new();
            for exp in &row.expects {
                if exp.unmet_with(branch_merged(main_root, exp.branch())) {
                    unmet.push(exp.branch().to_string());
                }
            }
            let outcome = if unmet.is_empty() {
                CheckOutcome::Pending
            } else {
                CheckOutcome::NoDoor { unmet }
            };
            reports.push(CheckReport {
                request_id: row.request_id,
                run_id: checked_run,
                status: "unknown".to_string(),
                outcome,
            });
            continue;
        };

        let run_info = read_run_info(binary, &checked_run).unwrap_or_default();
        let run_status = if run_info.status.is_empty() {
            "unknown".to_string()
        } else {
            run_info.status.clone()
        };
        let uat_merge_stop =
            crate::uat::uat_stop_config(main_root) == Some(crate::uat::UatStop::Merge);
        let verdict = decide(
            &row,
            &run_status,
            &|b| branch_merged(main_root, b),
            uat_merge_stop,
        );
        let outcome = match verdict {
            CheckVerdict::Pending => CheckOutcome::Pending,
            CheckVerdict::Met => {
                row.status = LedgerStatus::Met;
                let _ = write_row(main_root, &row);
                CheckOutcome::Met
            }
            CheckVerdict::NeedsOwner { unmet, lost_chain } => {
                row.status = LedgerStatus::NeedsOwner;
                let _ = write_row(main_root, &row);
                CheckOutcome::NeedsOwner { unmet, lost_chain }
            }
            CheckVerdict::WaitingOnOwner { unmet } => {
                row.status = LedgerStatus::NeedsOwner;
                let _ = write_row(main_root, &row);
                CheckOutcome::WaitingOnOwner { unmet }
            }
            CheckVerdict::FollowUp { unmet } => {
                if !dispatch {
                    CheckOutcome::ReportOnly { unmet }
                } else {
                    dispatch_followup(main_root, binary, project_id, &mut row, &run_status, unmet)
                }
            }
        };
        reports.push(CheckReport {
            request_id: row.request_id,
            run_id: checked_run,
            status: run_status,
            outcome,
        });
    }
    reports
}

fn dispatch_followup(
    main_root: &Path,
    binary: &Path,
    door_project_id: &str,
    row: &mut HandoffLedgerRow,
    run_status: &str,
    unmet: Vec<String>,
) -> CheckOutcome {
    let old_run = row.run_id.clone();
    let n = row.follow_ups.len() + 1;
    let tmp_dir = main_root.join(".bee").join("tmp");
    if let Err(e) = std::fs::create_dir_all(&tmp_dir) {
        return CheckOutcome::DispatchFailed {
            error: format!("could not create {}: {e}", tmp_dir.display()),
            unmet,
        };
    }
    let deliverables = unmet
        .iter()
        .map(|b| format!("branch {b} is not merged into main"))
        .collect::<Vec<_>>()
        .join("; ");
    let task_file = tmp_dir.join(format!("handoff-followup-{old_run}-{n}.md"));
    let task_body = format!(
        "Follow-up of handoff run {old_run}: it ended {run_status} but these deliverables are unmet: {deliverables}. Finish them through the bee chain (worktree merge from main), then report. Original task: {}",
        row.task_text
    );
    if let Err(e) = std::fs::write(&task_file, &task_body) {
        return CheckOutcome::DispatchFailed {
            error: format!("could not write follow-up task file: {e}"),
            unmet,
        };
    }
    let project = if row.project_id.trim().is_empty() {
        door_project_id
    } else {
        row.project_id.as_str()
    };
    let req_id = format!("bee-handoff-followup-{old_run}-{n}");
    let task_file_str = task_file.to_string_lossy().into_owned();
    let out = match Command::new(binary)
        .args([
            "dispatch",
            "--project",
            project,
            "--leader",
            "--follow-up-of",
            &old_run,
            "--handoff",
            "--request-id",
            &req_id,
            "--task-file",
            &task_file_str,
        ])
        .stdin(Stdio::null())
        .output()
    {
        Ok(o) => o,
        Err(e) => {
            return CheckOutcome::DispatchFailed {
                error: format!("failed to spawn waggledance dispatch: {e}"),
                unmet,
            };
        }
    };
    if !out.status.success() {
        return CheckOutcome::DispatchFailed {
            error: stderr_tail(&out.stderr, &out.stdout),
            unmet,
        };
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let Some(new_run_id) = parse_dispatch_run_id(&stdout) else {
        return CheckOutcome::DispatchFailed {
            error: "waggledance dispatch returned no run_id".to_string(),
            unmet,
        };
    };
    row.follow_ups.push(FollowUp {
        run_id: new_run_id.clone(),
        request_id: req_id,
        sent_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        reason: deliverables,
        parent_status: Some(run_status.to_string()),
    });
    row.run_id = new_run_id.clone();
    if let Err(e) = write_row(main_root, row) {
        return CheckOutcome::DispatchFailed {
            error: format!("dispatched run {new_run_id} but failed to update ledger row: {e}"),
            unmet,
        };
    }
    CheckOutcome::FollowUpSent { new_run_id, unmet }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(cwd: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git on PATH");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn ledger_row_round_trips_with_expected_json_shape() {
        let tmp = tempfile::tempdir().unwrap();
        let row = HandoffLedgerRow {
            request_id: "bee-handoff-sess-1-mark-abc123".to_string(),
            run_id: "run-42".to_string(),
            project_id: "proj-1".to_string(),
            session_id: "sess-1".to_string(),
            feature: "demo".to_string(),
            sent_at: "2026-11-24T10:00:00.000Z".to_string(),
            task_file: "/tmp/task.md".to_string(),
            task_text: "Finish demo".to_string(),
            expects: vec![Expectation::BranchMerged {
                branch: "wt/demo".to_string(),
            }],
            follow_ups: vec![FollowUp {
                run_id: "run-43".to_string(),
                request_id: "bee-handoff-followup-run-42-1".to_string(),
                sent_at: "2026-11-24T10:05:00.000Z".to_string(),
                reason: "branch wt/demo not merged".to_string(),
                parent_status: None,
            }],
            status: LedgerStatus::Open,
        };
        let path = write_row(tmp.path(), &row).unwrap();
        assert_eq!(path, ledger_dir(tmp.path()).join("bee-handoff-sess-1-mark-abc123.json"));
        let val: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["expects"][0]["kind"], "branch-merged");
        assert_eq!(val["expects"][0]["branch"], "wt/demo");
        assert_eq!(val["status"], "open");

        let mut closed = row.clone();
        closed.request_id = "bee-handoff-sess-1-mark-closed".to_string();
        closed.status = LedgerStatus::Met;
        write_row(tmp.path(), &closed).unwrap();

        let open = read_open_rows(tmp.path());
        assert_eq!(open, vec![row]);
    }

    #[test]
    fn branch_merged_reports_none_false_and_true() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        git(repo, &["init", "-b", "main"]);
        git(repo, &["config", "user.email", "test@example.com"]);
        git(repo, &["config", "user.name", "Test"]);
        std::fs::write(repo.join("a.txt"), "1\n").unwrap();
        git(repo, &["add", "a.txt"]);
        git(repo, &["commit", "-m", "init"]);

        assert_eq!(branch_merged(repo, "wt/missing"), None);

        git(repo, &["checkout", "-b", "wt/feat"]);
        std::fs::write(repo.join("b.txt"), "2\n").unwrap();
        git(repo, &["add", "b.txt"]);
        git(repo, &["commit", "-m", "feat"]);
        git(repo, &["checkout", "main"]);

        assert_eq!(branch_merged(repo, "wt/feat"), Some(false));

        git(repo, &["merge", "--no-ff", "wt/feat", "-m", "merge feat"]);
        assert_eq!(branch_merged(repo, "wt/feat"), Some(true));
    }

    fn sample_row(follow_up_count: usize) -> HandoffLedgerRow {
        let follow_ups = (1..=follow_up_count)
            .map(|i| FollowUp {
                run_id: format!("run-{i}"),
                request_id: format!("bee-handoff-followup-run-0-{i}"),
                sent_at: "2026-11-24T10:00:00.000Z".to_string(),
                reason: "branch wt/demo is not merged into main".to_string(),
                parent_status: None,
            })
            .collect();
        HandoffLedgerRow {
            request_id: "bee-handoff-s-mark-1".to_string(),
            run_id: "run-0".to_string(),
            project_id: "proj-1".to_string(),
            session_id: "s".to_string(),
            feature: "demo".to_string(),
            sent_at: "2026-11-24T10:00:00.000Z".to_string(),
            task_file: String::new(),
            task_text: "Finish demo".to_string(),
            expects: vec![Expectation::BranchMerged {
                branch: "wt/demo".to_string(),
            }],
            follow_ups,
            status: LedgerStatus::Open,
        }
    }

    #[test]
    fn decide_covers_pending_met_followup_and_needs_owner() {
        let row0 = sample_row(0);
        assert_eq!(decide(&row0, "working", &|_| Some(false), false), CheckVerdict::Pending);
        assert_eq!(decide(&row0, "queued", &|_| None, false), CheckVerdict::Pending);
        assert_eq!(decide(&row0, "done", &|_| Some(true), false), CheckVerdict::Met);
        assert_eq!(
            decide(&row0, "done", &|_| Some(false), false),
            CheckVerdict::FollowUp {
                unmet: vec!["wt/demo".to_string()]
            }
        );
        assert_eq!(
            decide(&row0, "lost", &|_| None, false),
            CheckVerdict::FollowUp {
                unmet: vec!["wt/demo".to_string()]
            }
        );
        let row3 = sample_row(3);
        assert_eq!(
            decide(&row3, "done", &|_| Some(false), false),
            CheckVerdict::NeedsOwner {
                unmet: vec!["wt/demo".to_string()],
                lost_chain: false
            }
        );
    }

    #[test]
    fn decide_if_created_is_unmet_only_when_branch_exists_unmerged() {
        let mut row = sample_row(0);
        row.expects = vec![Expectation::BranchMergedIfCreated {
            branch: "wt/demo".to_string(),
        }];
        assert_eq!(decide(&row, "done", &|_| None, false), CheckVerdict::Met);
        assert_eq!(decide(&row, "done", &|_| Some(true), false), CheckVerdict::Met);
        assert_eq!(
            decide(&row, "done", &|_| Some(false), false),
            CheckVerdict::FollowUp {
                unmet: vec!["wt/demo".to_string()]
            }
        );
        assert_eq!(decide(&row, "working", &|_| Some(false), false), CheckVerdict::Pending);
    }

    #[test]
    fn if_created_row_round_trips_and_old_rows_still_parse() {
        let tmp = tempfile::tempdir().unwrap();
        let mut row = sample_row(0);
        row.expects = vec![Expectation::BranchMergedIfCreated {
            branch: "wt/demo".to_string(),
        }];
        let path = write_row(tmp.path(), &row).unwrap();
        let val: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(val["expects"][0]["kind"], "branch-merged-if-created");
        assert_eq!(read_open_rows(tmp.path()), vec![row]);

        let old: HandoffLedgerRow = serde_json::from_value(serde_json::json!({
            "request_id": "r", "run_id": "run-1", "project_id": "p", "session_id": "s",
            "feature": "demo", "sent_at": "t", "task_file": "", "task_text": "x",
            "expects": [{"kind": "branch-merged", "branch": "wt/demo"}],
            "follow_ups": [], "status": "open"
        }))
        .unwrap();
        assert_eq!(
            old.expects,
            vec![Expectation::BranchMerged {
                branch: "wt/demo".to_string()
            }]
        );
    }

    fn held_task_row(text: &str) -> HandoffLedgerRow {
        let mut row = sample_row(0);
        row.task_text = text.to_string();
        row
    }

    #[test]
    fn decide_waits_on_owner_when_task_text_holds_the_merge() {
        let row = held_task_row("Standing orders: merge the worktree on the owner's ok.");
        assert_eq!(
            decide(&row, "done", &|_| Some(false), false),
            CheckVerdict::WaitingOnOwner {
                unmet: vec!["wt/demo".to_string()]
            }
        );
    }

    #[test]
    fn decide_waits_on_owner_when_uat_stop_is_merge() {
        let row = sample_row(0);
        assert_eq!(
            decide(&row, "done", &|_| Some(false), true),
            CheckVerdict::WaitingOnOwner {
                unmet: vec!["wt/demo".to_string()]
            }
        );
    }

    #[test]
    fn decide_stops_after_a_lost_follow_up_of_a_lost_run() {
        let mut row = sample_row(1);
        row.follow_ups[0].parent_status = Some("lost".to_string());
        assert_eq!(
            decide(&row, "lost", &|_| Some(false), false),
            CheckVerdict::NeedsOwner {
                unmet: vec!["wt/demo".to_string()],
                lost_chain: true
            }
        );
        assert_eq!(
            decide(&sample_row(0), "lost", &|_| Some(false), false),
            CheckVerdict::FollowUp {
                unmet: vec!["wt/demo".to_string()]
            }
        );
    }

    #[test]
    fn old_ledger_json_without_parent_status_still_parses() {
        let raw = r#"{"run_id":"run-1","request_id":"r-1","sent_at":"2026-11-24T10:00:00.000Z","reason":"x"}"#;
        let f: FollowUp = serde_json::from_str(raw).unwrap();
        assert_eq!(f.parent_status, None);
    }

    #[test]
    fn check_all_with_no_door_lists_unmet_and_dispatches_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        git(repo, &["init", "-b", "main"]);
        git(repo, &["config", "user.email", "test@example.com"]);
        git(repo, &["config", "user.name", "Test"]);
        std::fs::write(repo.join("a.txt"), "1\n").unwrap();
        git(repo, &["add", "a.txt"]);
        git(repo, &["commit", "-m", "init"]);

        assert!(check_all(repo, &HandoffDoor::Absent, true).is_empty());

        let row = sample_row(0);
        write_row(repo, &row).unwrap();
        let reports = check_all(repo, &HandoffDoor::Absent, true);
        assert_eq!(reports.len(), 1);
        assert_eq!(
            reports[0].outcome,
            CheckOutcome::NoDoor {
                unmet: vec!["wt/demo".to_string()]
            }
        );
        assert_eq!(
            format_report_line(&reports[0]),
            "[handoff_check] bee-handoff-s-mark-1 run run-0: no door: wt/demo"
        );
        let open = read_open_rows(repo);
        assert_eq!(open.len(), 1);
        assert!(open[0].follow_ups.is_empty());
    }

    fn repo_with_config(config: &str) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path();
        git(repo, &["init", "-b", "main"]);
        git(repo, &["config", "user.email", "test@example.com"]);
        git(repo, &["config", "user.name", "Test"]);
        std::fs::write(repo.join("a.txt"), "1\n").unwrap();
        git(repo, &["add", "a.txt"]);
        git(repo, &["commit", "-m", "init"]);
        git(repo, &["branch", "wt/demo"]);
        git(repo, &["checkout", "-q", "wt/demo"]);
        std::fs::write(repo.join("b.txt"), "2\n").unwrap();
        git(repo, &["add", "b.txt"]);
        git(repo, &["commit", "-m", "work"]);
        git(repo, &["checkout", "-q", "main"]);
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        std::fs::write(repo.join(".bee").join("config.json"), config).unwrap();
        tmp
    }

    fn fake_waggledance(dir: &Path) -> (PathBuf, PathBuf) {
        fake_waggledance_with_status(dir, "done")
    }

    fn fake_waggledance_with_status(dir: &Path, status: &str) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let log = dir.join("calls.log");
        let script = dir.join("waggledance");
        let body = format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\nif [ \"$1\" = runs ]; then echo '{{\"runs\":[{{\"status\":\"{status}\",\"task\":\"Finish demo\"}}]}}'; exit 0; fi\nif [ \"$1\" = dispatch ]; then echo '{{\"run_id\":\"run-new\"}}'; exit 0; fi\nexit 1\n",
            log.display()
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        (script, log)
    }

    fn dispatch_calls(log: &Path) -> usize {
        std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("dispatch"))
            .count()
    }

    #[test]
    fn check_all_with_uat_stop_merge_closes_row_needs_owner_and_dispatches_nothing() {
        let tmp = repo_with_config(r#"{"uat_stop":"merge"}"#);
        let repo = tmp.path();
        let bin_dir = tempfile::tempdir().unwrap();
        let (binary, log) = fake_waggledance(bin_dir.path());
        let door = HandoffDoor::Present {
            binary,
            project_id: "proj-1".to_string(),
        };
        write_row(repo, &sample_row(0)).unwrap();

        let reports = check_all(repo, &door, true);

        assert_eq!(reports.len(), 1);
        assert_eq!(
            reports[0].outcome,
            CheckOutcome::WaitingOnOwner {
                unmet: vec!["wt/demo".to_string()]
            }
        );
        assert_eq!(dispatch_calls(&log), 0);
        assert!(std::fs::read_to_string(&log).unwrap().contains("runs show run-0"));
        let raw = std::fs::read_to_string(ledger_dir(repo).join("bee-handoff-s-mark-1.json")).unwrap();
        let row: HandoffLedgerRow = serde_json::from_str(&raw).unwrap();
        assert_eq!(row.status, LedgerStatus::NeedsOwner);
        assert!(row.follow_ups.is_empty());
        assert_eq!(row.run_id, "run-0");
        assert!(read_open_rows(repo).is_empty());
    }

    #[test]
    fn check_all_without_merge_stop_dispatches_through_the_same_fake() {
        let tmp = repo_with_config(r#"{"uat_stop":"off"}"#);
        let repo = tmp.path();
        let bin_dir = tempfile::tempdir().unwrap();
        let (binary, log) = fake_waggledance(bin_dir.path());
        let door = HandoffDoor::Present {
            binary,
            project_id: "proj-1".to_string(),
        };
        write_row(repo, &sample_row(0)).unwrap();

        let reports = check_all(repo, &door, true);

        assert_eq!(
            reports[0].outcome,
            CheckOutcome::FollowUpSent {
                new_run_id: "run-new".to_string(),
                unmet: vec!["wt/demo".to_string()]
            }
        );
        assert_eq!(dispatch_calls(&log), 1);
        let open = read_open_rows(repo);
        assert_eq!(open[0].follow_ups[0].parent_status.as_deref(), Some("done"));
    }

    fn report(status: &str, outcome: CheckOutcome) -> CheckReport {
        CheckReport {
            request_id: "bee-handoff-s-mark-1".to_string(),
            run_id: "run-1".to_string(),
            status: status.to_string(),
            outcome,
        }
    }

    #[test]
    fn report_line_names_the_owner_wait_and_the_lost_chain() {
        assert_eq!(
            format_report_line(&report(
                "done",
                CheckOutcome::WaitingOnOwner {
                    unmet: vec!["wt/demo".to_string()]
                }
            )),
            "[handoff_check] bee-handoff-s-mark-1 run run-1: waiting on owner: branch wt/demo waits for the owner's merge approval"
        );
        assert_eq!(
            format_report_line(&report(
                "lost",
                CheckOutcome::NeedsOwner {
                    unmet: vec!["wt/demo".to_string()],
                    lost_chain: true
                }
            )),
            "[handoff_check] bee-handoff-s-mark-1 run run-1: needs-owner: follow-up run run-1 of a lost run also ended lost; unmet: wt/demo"
        );
    }

    #[test]
    fn report_line_names_the_follow_up_limit_for_a_lost_run_whose_parent_was_not_lost() {
        let mut row = sample_row(3);
        row.follow_ups[2].parent_status = Some("done".to_string());
        let verdict = decide(&row, "lost", &|_| Some(false), false);
        let (unmet, lost_chain) = match verdict {
            CheckVerdict::NeedsOwner { unmet, lost_chain } => (unmet, lost_chain),
            other => panic!("expected needs-owner, got {other:?}"),
        };
        let line = format_report_line(&report(
            "lost",
            CheckOutcome::NeedsOwner { unmet, lost_chain },
        ));
        assert!(!line.contains("of a lost run"), "{line}");
        assert!(line.contains("3 follow-ups did not merge"), "{line}");
        assert!(line.contains("wt/demo"), "{line}");
    }

    fn check_lost_run(row: HandoffLedgerRow) -> (CheckReport, usize, HandoffLedgerRow) {
        let tmp = repo_with_config(r#"{"uat_stop":"off"}"#);
        let repo = tmp.path();
        let bin_dir = tempfile::tempdir().unwrap();
        let (binary, log) = fake_waggledance_with_status(bin_dir.path(), "lost");
        let door = HandoffDoor::Present {
            binary,
            project_id: "proj-1".to_string(),
        };
        let request_id = row.request_id.clone();
        write_row(repo, &row).unwrap();
        let mut reports = check_all(repo, &door, true);
        assert_eq!(reports.len(), 1);
        assert!(read_open_rows(repo).is_empty());
        let raw = std::fs::read_to_string(ledger_dir(repo).join(format!("{request_id}.json"))).unwrap();
        let stored: HandoffLedgerRow = serde_json::from_str(&raw).unwrap();
        (reports.remove(0), dispatch_calls(&log), stored)
    }

    #[test]
    fn check_all_reports_the_follow_up_limit_for_a_lost_run_whose_parent_was_done() {
        let mut row = sample_row(3);
        row.run_id = "run-3".to_string();
        row.follow_ups[2].parent_status = Some("done".to_string());

        let (report, dispatched, stored) = check_lost_run(row);

        assert_eq!(dispatched, 0);
        assert_eq!(stored.status, LedgerStatus::NeedsOwner);
        assert_eq!(stored.follow_ups.len(), 3);
        assert_eq!(stored.run_id, "run-3");
        assert_eq!(report.status, "lost");
        assert_eq!(
            format_report_line(&report),
            "[handoff_check] bee-handoff-s-mark-1 run run-3: needs-owner: 3 follow-ups did not merge; unmet: wt/demo"
        );
    }

    #[test]
    fn check_all_names_the_lost_chain_for_a_lost_follow_up_of_a_lost_run() {
        let mut row = sample_row(1);
        row.run_id = "run-1".to_string();
        row.follow_ups[0].parent_status = Some("lost".to_string());

        let (report, dispatched, stored) = check_lost_run(row);

        assert_eq!(dispatched, 0);
        assert_eq!(stored.status, LedgerStatus::NeedsOwner);
        assert_eq!(stored.follow_ups.len(), 1);
        assert_eq!(
            format_report_line(&report),
            "[handoff_check] bee-handoff-s-mark-1 run run-1: needs-owner: follow-up run run-1 of a lost run also ended lost; unmet: wt/demo"
        );
    }

    #[test]
    fn task_that_mentions_merge_without_owner_approval_still_gets_a_follow_up() {
        for text in [
            "Finish demo and merge the worktree into main.",
            "Merge wt/demo. Ask the owner if anything is unclear.",
        ] {
            assert_eq!(
                decide(&held_task_row(text), "done", &|_| Some(false), false),
                CheckVerdict::FollowUp {
                    unmet: vec!["wt/demo".to_string()]
                },
                "{text}"
            );
        }
    }

    fn check_done_if_created_row(repo: &Path) -> (CheckReport, usize, HandoffLedgerRow) {
        let bin_dir = tempfile::tempdir().unwrap();
        let (binary, log) = fake_waggledance(bin_dir.path());
        let door = HandoffDoor::Present {
            binary,
            project_id: "proj-1".to_string(),
        };
        let mut row = sample_row(0);
        row.expects = vec![Expectation::BranchMergedIfCreated {
            branch: "wt/x".to_string(),
        }];
        write_row(repo, &row).unwrap();
        let mut reports = check_all(repo, &door, true);
        assert_eq!(reports.len(), 1);
        let raw = std::fs::read_to_string(ledger_dir(repo).join(format!("{}.json", row.request_id))).unwrap();
        let stored: HandoffLedgerRow = serde_json::from_str(&raw).unwrap();
        (reports.remove(0), dispatch_calls(&log), stored)
    }

    fn commit_on_wt_x(repo: &Path) {
        git(repo, &["checkout", "-q", "-b", "wt/x"]);
        std::fs::write(repo.join("x.txt"), "x\n").unwrap();
        git(repo, &["add", "x.txt"]);
        git(repo, &["commit", "-m", "x"]);
        git(repo, &["checkout", "-q", "main"]);
    }

    #[test]
    fn check_all_sends_a_follow_up_when_an_if_created_branch_exists_unmerged_after_done() {
        let tmp = repo_with_config(r#"{"uat_stop":"off"}"#);
        let repo = tmp.path();
        commit_on_wt_x(repo);

        let (report, dispatched, stored) = check_done_if_created_row(repo);

        assert_eq!(report.status, "done");
        assert_eq!(
            report.outcome,
            CheckOutcome::FollowUpSent {
                new_run_id: "run-new".to_string(),
                unmet: vec!["wt/x".to_string()]
            }
        );
        assert_eq!(dispatched, 1);
        assert_eq!(stored.status, LedgerStatus::Open);
        assert_eq!(stored.follow_ups.len(), 1);
        assert_eq!(stored.follow_ups[0].parent_status.as_deref(), Some("done"));
        assert_eq!(stored.run_id, "run-new");
    }

    #[test]
    fn check_all_marks_met_when_an_if_created_branch_was_never_created() {
        let tmp = repo_with_config(r#"{"uat_stop":"off"}"#);
        let repo = tmp.path();

        let (report, dispatched, stored) = check_done_if_created_row(repo);

        assert_eq!(report.outcome, CheckOutcome::Met);
        assert_eq!(dispatched, 0);
        assert_eq!(stored.status, LedgerStatus::Met);
        assert!(stored.follow_ups.is_empty());
        assert!(read_open_rows(repo).is_empty());
    }

    #[test]
    fn check_all_marks_met_when_an_if_created_branch_is_merged_into_main() {
        let tmp = repo_with_config(r#"{"uat_stop":"off"}"#);
        let repo = tmp.path();
        commit_on_wt_x(repo);
        git(repo, &["merge", "--no-ff", "wt/x", "-m", "merge x"]);

        let (report, dispatched, stored) = check_done_if_created_row(repo);

        assert_eq!(report.outcome, CheckOutcome::Met);
        assert_eq!(dispatched, 0);
        assert_eq!(stored.status, LedgerStatus::Met);
        assert!(stored.follow_ups.is_empty());
    }
}
