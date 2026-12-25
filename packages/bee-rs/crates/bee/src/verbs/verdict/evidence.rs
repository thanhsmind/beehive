use super::decide::{CritResult, Outcome, RunState, Tests};
use super::fields as f;
use super::request::{same_sha, CiBlock, Criterion, Evidence, Executor};
use crate::verbs::ci_group::{self, Run, Verdict as CiVerdict};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Ctx<'a> {
    pub root: &'a Path,
    pub expected: Option<&'a str>,
}

enum Seen {
    Found { outcome: Outcome, reason: Option<&'static str>, sha: Option<String>, tests: Option<Tests>, run_hint: RunState },
    NotFound(&'static str),
}

fn found(outcome: Outcome, reason: Option<&'static str>) -> Seen {
    Seen::Found { outcome, reason, sha: None, tests: None, run_hint: RunState::Finished }
}

pub fn confine(root: &Path, rel: &str) -> Option<PathBuf> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() || !rel_path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return None;
    }
    let joined = root.join(rel_path);
    let real = joined.canonicalize().ok()?;
    let real_root = root.canonicalize().ok()?;
    real.starts_with(real_root).then_some(real)
}

fn trusted(executor: &Executor, prefix: &str) -> bool {
    matches!(
        (prefix, executor),
        (f::REF_TEST, Executor::BeeTest) | (f::REF_CI, Executor::CiGithub) | (f::REF_RERUN, Executor::RerunIsolated) | (f::REF_ARTIFACT, Executor::Reviewer)
    )
}

fn prefix_of(evidence_ref: &str) -> Option<&'static str> {
    [f::REF_TEST, f::REF_CI, f::REF_ARTIFACT, f::REF_RERUN].into_iter().find(|p| evidence_ref.starts_with(p))
}

pub fn resolve(ctx: &Ctx, criterion: &Criterion, evidence: Option<&Evidence>) -> CritResult {
    let Some(ev) = evidence else {
        return CritResult::blank(criterion, Outcome::Missing, Some(f::R_EVIDENCE_MISSING));
    };
    let mut out = CritResult::blank(criterion, Outcome::Missing, Some(f::R_EVIDENCE_MISSING));
    out.executor = ev.executor.as_str().to_string();
    out.evidence_ref = ev.evidence_ref.clone();
    let Some(evidence_ref) = ev.evidence_ref.as_deref() else {
        return out;
    };
    if ev.executor == Executor::SelfReported {
        out.reason = Some(f::R_SELF_REPORTED);
        return out;
    }
    let Some(prefix) = prefix_of(evidence_ref) else {
        out.reason = Some(f::R_DANGLING_EVIDENCE);
        return out;
    };
    if !trusted(&ev.executor, prefix) {
        out.reason = Some(f::R_UNTRUSTED);
        return out;
    }
    let body = &evidence_ref[prefix.len()..];
    let seen = match prefix {
        f::REF_TEST => test_record(ctx.root, body),
        f::REF_CI => ci_run(ctx.root, body, ev.runs_file.as_deref()),
        f::REF_ARTIFACT => artifact(ctx.root, body),
        _ => rerun(ctx.root, body, ctx.expected),
    };
    out.observed_at = Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
    match seen {
        Seen::NotFound(reason) => {
            out.reason = Some(reason);
        }
        Seen::Found { outcome, reason, sha, tests, run_hint } => {
            out.tests = tests;
            out.run_hint = run_hint;
            let revision_bad = sha.as_deref().is_some_and(|s| ctx.expected.is_none_or(|e| !same_sha(s, e)));
            if revision_bad {
                out.outcome = Outcome::Stale;
                out.reason = Some(if ctx.expected.is_none() { f::R_NO_EXPECTED_REVISION } else { f::R_WRONG_REVISION });
            } else {
                out.outcome = outcome;
                out.reason = reason;
            }
        }
    }
    out
}

pub fn evidence_sha(evidence_ref: &str) -> Option<String> {
    let prefix = prefix_of(evidence_ref)?;
    let body = &evidence_ref[prefix.len()..];
    match prefix {
        f::REF_TEST => body.rsplit_once('#').map(|(_, s)| s.to_string()),
        f::REF_CI => body.rsplit_once('@').map(|(_, s)| s.to_string()),
        _ => None,
    }
}

fn test_record(root: &Path, body: &str) -> Seen {
    let Some((rel, sha)) = body.rsplit_once('#') else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(path) = confine(root, rel) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Ok(record) = serde_json::from_str::<Value>(&raw) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let head = record.get("head").and_then(Value::as_str).unwrap_or("");
    if !same_sha(head, sha) {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    }
    let commands = record.get("commands").and_then(Value::as_array).cloned().unwrap_or_default();
    let exits: Vec<Option<i64>> = commands.iter().map(|c| c.get("exit").and_then(Value::as_i64)).collect();
    let passed = exits.iter().filter(|e| **e == Some(0)).count() as u64;
    let ran = exits.len() as u64;
    let exit_code = exits.iter().flatten().copied().find(|e| *e != 0).unwrap_or(0);
    let tests = Some(Tests { ran, passed, failed: ran - passed, skipped: 0, exit_code });
    let green = record.get("green").and_then(Value::as_bool) == Some(true);
    let (outcome, reason, hint) = if ran == 0 {
        (Outcome::Missing, Some(f::R_ZERO_TESTS), RunState::Finished)
    } else if green && passed == ran {
        (Outcome::Pass, None, RunState::Finished)
    } else {
        (Outcome::Fail, Some(f::R_TEST_RED), RunState::Failed)
    };
    Seen::Found { outcome, reason, sha: Some(sha.to_string()), tests, run_hint: hint }
}

fn ci_run(root: &Path, body: &str, runs_file: Option<&str>) -> Seen {
    let Some((id_text, sha)) = body.split_once('@') else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Ok(run_id) = id_text.parse::<u64>() else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let runs: Result<Vec<Run>, String> = match runs_file {
        Some(rel) => match confine(root, rel).and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(raw) => ci_group::parse_runs(&raw),
            None => Err("runs file unreadable".to_string()),
        },
        None => ci_group::fetch_runs(root, sha),
    };
    let Ok(runs) = runs else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(cited) = runs.iter().find(|r| r.database_id == run_id && same_sha(&r.head_sha, sha)) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let report = ci_group::evaluate(sha, std::slice::from_ref(&cited.name), &runs);
    let verdict = report.rows.first().map_or(CiVerdict::Missing, |r| r.verdict);
    let sha = Some(sha.to_string());
    let (outcome, reason, hint) = match verdict {
        CiVerdict::Green => (Outcome::Pass, None, RunState::Finished),
        CiVerdict::Red => (Outcome::Fail, Some(f::R_CI_FAILED), RunState::Failed),
        CiVerdict::Cancelled => (Outcome::Missing, Some(f::R_CI_CANCELLED), RunState::Cancelled),
        CiVerdict::Pending => (Outcome::Missing, Some(f::R_CI_PENDING), RunState::Running),
        CiVerdict::Missing => (Outcome::Missing, Some(f::R_CI_MISSING), RunState::Finished),
        CiVerdict::WrongSha => (Outcome::Stale, Some(f::R_WRONG_REVISION), RunState::Finished),
    };
    Seen::Found { outcome, reason, sha, tests: None, run_hint: hint }
}

pub fn ci_block(ctx: &Ctx, block: &CiBlock) -> Option<CritResult> {
    if !block.required {
        return None;
    }
    let crit = Criterion { id: f::CI.to_string(), text: String::new(), required: true, scope: Vec::new(), evidence_kind: f::CI.to_string() };
    let mut out = CritResult::blank(&crit, Outcome::Missing, Some(f::R_CI_MISSING));
    out.executor = f::EXEC_CI.to_string();
    let Some(sha) = ctx.expected else {
        out.outcome = Outcome::Stale;
        out.reason = Some(f::R_NO_EXPECTED_REVISION);
        return Some(out);
    };
    let runs = match block.runs_file.as_deref() {
        Some(rel) => confine(ctx.root, rel).and_then(|p| std::fs::read_to_string(p).ok()).ok_or_else(|| "runs file unreadable".to_string()).and_then(|raw| ci_group::parse_runs(&raw)),
        None => ci_group::fetch_runs(ctx.root, sha),
    };
    let Ok(runs) = runs else { return Some(out) };
    if block.checks.is_empty() {
        return Some(out);
    }
    out.observed_at = Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
    let rows = ci_group::evaluate(sha, &block.checks, &runs).rows;
    let seen = |v: CiVerdict| rows.iter().any(|r| r.verdict == v);
    let (outcome, reason, hint) = if seen(CiVerdict::Red) {
        (Outcome::Fail, Some(f::R_CI_FAILED), RunState::Failed)
    } else if seen(CiVerdict::WrongSha) {
        (Outcome::Stale, Some(f::R_WRONG_REVISION), RunState::Finished)
    } else if seen(CiVerdict::Cancelled) {
        (Outcome::Missing, Some(f::R_CI_CANCELLED), RunState::Cancelled)
    } else if seen(CiVerdict::Missing) {
        (Outcome::Missing, Some(f::R_CI_MISSING), RunState::Finished)
    } else if seen(CiVerdict::Pending) {
        (Outcome::Missing, Some(f::R_CI_PENDING), RunState::Running)
    } else {
        (Outcome::Pass, None, RunState::Finished)
    };
    out.outcome = outcome;
    out.reason = reason;
    out.run_hint = hint;
    Some(out)
}

fn artifact(root: &Path, body: &str) -> Seen {
    let Some((rel, digest)) = body.rsplit_once('@') else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(path) = confine(root, rel) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Ok(bytes) = std::fs::read(path) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual.eq_ignore_ascii_case(digest.trim()) {
        found(Outcome::Pass, None)
    } else {
        found(Outcome::Stale, Some(f::R_DIGEST_MISMATCH))
    }
}

fn cell_verify(root: &Path, cell_id: &str) -> Option<String> {
    if cell_id.is_empty() || !cell_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) || cell_id.starts_with('.') {
        return None;
    }
    let raw = std::fs::read_to_string(root.join(".bee").join("cells").join(format!("{cell_id}.json"))).ok()?;
    let cell: Value = serde_json::from_str(&raw).ok()?;
    cell.get("verify").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

pub(super) struct TempWorktree {
    repo: PathBuf,
    dir: PathBuf,
}

impl TempWorktree {
    pub(super) fn path(&self) -> &Path {
        &self.dir
    }

    pub(super) fn add(repo: &Path, sha: &str) -> Option<TempWorktree> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("bee-verdict-{}-{nanos}", std::process::id()));
        let status = Command::new("git")
            .current_dir(repo)
            .args(["worktree", "add", "--detach", "--quiet"])
            .arg(&dir)
            .arg(sha)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()?;
        status.success().then(|| TempWorktree { repo: repo.to_path_buf(), dir })
    }
}

impl Drop for TempWorktree {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .current_dir(&self.repo)
            .args(["worktree", "remove", "--force"])
            .arg(&self.dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = Command::new("git").current_dir(&self.repo).args(["worktree", "prune"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn rerun(root: &Path, cell_id: &str, expected: Option<&str>) -> Seen {
    let Some(verify) = cell_verify(root, cell_id) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(sha) = expected.filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(tree) = TempWorktree::add(root, sha) else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Some(mut shell) = crate::shell::command() else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let status = shell.arg("-c").arg(&verify).current_dir(&tree.dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let exit = status.ok().and_then(|s| s.code());
    let tests = Some(Tests { ran: 1, passed: u64::from(exit == Some(0)), failed: u64::from(exit != Some(0)), skipped: 0, exit_code: exit.map_or(-1, i64::from) });
    let (outcome, reason, hint) = if exit == Some(0) { (Outcome::Pass, None, RunState::Finished) } else { (Outcome::Fail, Some(f::R_RERUN_FAILED), RunState::Failed) };
    Seen::Found { outcome, reason, sha: Some(sha.to_string()), tests, run_hint: hint }
}
