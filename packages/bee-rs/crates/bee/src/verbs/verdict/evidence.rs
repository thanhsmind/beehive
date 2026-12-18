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
    pub ci_fixture: bool,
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
        f::REF_CI => ci_run(ctx.root, body, ev.runs_file.as_deref().filter(|_| ctx.ci_fixture), ctx.ci_fixture),
        f::REF_ARTIFACT => artifact(ctx.root, body),
        _ => rerun(ctx.root, body, ctx.expected),
    };
    out.observed_at = Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string());
    if prefix == f::REF_CI && ctx.ci_fixture && (ev.runs_file.is_some() || ci_group::env_runs_file().is_some()) {
        out.executor = f::EXEC_FIXTURE.to_string();
    }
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

fn verdict_runs(root: &Path, sha: &str, runs_file: Option<&str>, fixture: bool) -> Result<Vec<Run>, String> {
    match runs_file {
        Some(rel) => confine(root, rel).and_then(|p| std::fs::read_to_string(p).ok()).ok_or_else(|| "runs file unreadable".to_string()).and_then(|raw| ci_group::parse_runs(&raw)),
        None if fixture => ci_group::fetch_runs(root, sha),
        None => ci_group::fetch_gh_runs(root, sha),
    }
}

fn ci_run(root: &Path, body: &str, runs_file: Option<&str>, fixture: bool) -> Seen {
    let Some((id_text, sha)) = body.split_once('@') else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let Ok(run_id) = id_text.parse::<u64>() else {
        return Seen::NotFound(f::R_DANGLING_EVIDENCE);
    };
    let runs = verdict_runs(root, sha, runs_file, fixture);
    let Ok(runs) = runs else {
        return Seen::NotFound(if runs_file.is_some() { f::R_DANGLING_EVIDENCE } else { f::R_CI_MISSING });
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
    let fixture = ctx.ci_fixture && (block.runs_file.is_some() || ci_group::env_runs_file().is_some());
    if fixture {
        out.executor = f::EXEC_FIXTURE.to_string();
    }
    let runs = verdict_runs(ctx.root, sha, block.runs_file.as_deref().filter(|_| ctx.ci_fixture), ctx.ci_fixture);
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

struct TempWorktree {
    repo: PathBuf,
    dir: PathBuf,
}

impl TempWorktree {
    fn add(repo: &Path, sha: &str) -> Option<TempWorktree> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::verdict::request::Criterion;

    const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn crit() -> Criterion {
        Criterion { id: "c".into(), text: String::new(), required: true, scope: vec![], evidence_kind: String::new() }
    }

    fn ev(r: &str, executor: &str) -> Evidence {
        Evidence { criterion_id: "c".into(), evidence_ref: Some(r.into()), executor: Executor::parse(executor), runs_file: None }
    }

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn run_it(root: &Path, e: &Evidence) -> CritResult {
        resolve(&Ctx { root, expected: Some(SHA), ci_fixture: true }, &crit(), Some(e))
    }

    #[test]
    fn verdict_evidence_confine_refuses_escapes() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a/b.txt", "x");
        assert!(confine(dir.path(), "a/b.txt").is_some());
        assert!(confine(dir.path(), "../x").is_none());
        assert!(confine(dir.path(), "a/../a/b.txt").is_none());
        assert!(confine(dir.path(), dir.path().join("a/b.txt").to_str().unwrap()).is_none());
        assert!(confine(dir.path(), "a/nope.txt").is_none());
    }

    #[test]
    fn verdict_evidence_test_record_must_carry_the_sha_and_exit_zero() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "r.json", &format!(r#"{{"green":true,"head":"{SHA}","commands":[{{"command":"x","exit":0}}]}}"#));
        let ok = run_it(dir.path(), &ev(&format!("bee-test-record:r.json#{SHA}"), "bee-test"));
        assert_eq!(ok.outcome, Outcome::Pass);
        assert_eq!(ok.tests.unwrap().ran, 1);
        let other = run_it(dir.path(), &ev("bee-test-record:r.json#bbbb", "bee-test"));
        assert_eq!(other.reason, Some(f::R_DANGLING_EVIDENCE));
        let gone = run_it(dir.path(), &ev(&format!("bee-test-record:gone.json#{SHA}"), "bee-test"));
        assert_eq!(gone.reason, Some(f::R_DANGLING_EVIDENCE));
        write(dir.path(), "red.json", &format!(r#"{{"green":false,"head":"{SHA}","commands":[{{"command":"x","exit":1}}]}}"#));
        let red = run_it(dir.path(), &ev(&format!("bee-test-record:red.json#{SHA}"), "bee-test"));
        assert_eq!((red.outcome, red.reason), (Outcome::Fail, Some(f::R_TEST_RED)));
        write(dir.path(), "zero.json", &format!(r#"{{"green":true,"head":"{SHA}","commands":[]}}"#));
        let zero = run_it(dir.path(), &ev(&format!("bee-test-record:zero.json#{SHA}"), "bee-test"));
        assert_eq!((zero.outcome, zero.reason), (Outcome::Missing, Some(f::R_ZERO_TESTS)));
    }

    #[test]
    fn verdict_evidence_a_record_for_another_revision_is_stale_never_pass() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "r.json", r#"{"green":true,"head":"bbbb","commands":[{"command":"x","exit":0}]}"#);
        let got = run_it(dir.path(), &ev("bee-test-record:r.json#bbbb", "bee-test"));
        assert_eq!((got.outcome, got.reason), (Outcome::Stale, Some(f::R_WRONG_REVISION)));
        let none = resolve(&Ctx { root: dir.path(), expected: None, ci_fixture: false }, &crit(), Some(&ev("bee-test-record:r.json#bbbb", "bee-test")));
        assert_eq!(none.reason, Some(f::R_NO_EXPECTED_REVISION));
    }

    #[test]
    fn verdict_evidence_self_reported_and_mismatched_executors_never_pass() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "r.json", &format!(r#"{{"green":true,"head":"{SHA}","commands":[{{"exit":0}}]}}"#));
        let r = format!("bee-test-record:r.json#{SHA}");
        assert_eq!(run_it(dir.path(), &ev(&r, "self-reported")).reason, Some(f::R_SELF_REPORTED));
        assert_eq!(run_it(dir.path(), &ev(&r, "human")).reason, Some(f::R_UNTRUSTED));
        assert_eq!(run_it(dir.path(), &ev(&r, "ci:github")).reason, Some(f::R_UNTRUSTED));
        assert_eq!(run_it(dir.path(), &ev("mystery:1", "bee-test")).reason, Some(f::R_DANGLING_EVIDENCE));
        let none = resolve(&Ctx { root: dir.path(), expected: Some(SHA), ci_fixture: true }, &crit(), None);
        assert_eq!(none.reason, Some(f::R_EVIDENCE_MISSING));
    }

    #[test]
    fn verdict_evidence_ci_uses_the_ci_check_decision_and_the_cited_run_must_exist() {
        let dir = tempfile::tempdir().unwrap();
        let runs = |conclusion: &str, status: &str| format!(r#"[{{"name":"CI","headSha":"{SHA}","status":"{status}","conclusion":"{conclusion}","databaseId":7,"event":"push"}}]"#);
        let check = |body: String, id: &str| {
            write(dir.path(), "runs.json", &body);
            let mut e = ev(&format!("ci:{id}@{SHA}"), "ci:github");
            e.runs_file = Some("runs.json".into());
            run_it(dir.path(), &e)
        };
        assert_eq!(check(runs("success", "completed"), "7").outcome, Outcome::Pass);
        let timed = check(runs("timed_out", "completed"), "7");
        assert_eq!((timed.outcome, timed.reason), (Outcome::Fail, Some(f::R_CI_FAILED)));
        let cancelled = check(runs("cancelled", "completed"), "7");
        assert_eq!((cancelled.outcome, cancelled.reason, cancelled.run_hint), (Outcome::Missing, Some(f::R_CI_CANCELLED), RunState::Cancelled));
        assert_eq!(check(runs("", "in_progress"), "7").reason, Some(f::R_CI_PENDING));
        assert_eq!(check(runs("success", "completed"), "8").reason, Some(f::R_DANGLING_EVIDENCE));
    }

    #[test]
    fn verdict_evidence_the_ci_block_needs_every_named_check_green_on_the_expected_sha() {
        let dir = tempfile::tempdir().unwrap();
        let run = |name: &str, sha: &str, status: &str, conclusion: &str, id: u64| format!(r#"{{"name":"{name}","headSha":"{sha}","status":"{status}","conclusion":"{conclusion}","databaseId":{id},"event":"push"}}"#);
        let check = |runs: Vec<String>, checks: &[&str]| {
            write(dir.path(), "runs.json", &format!("[{}]", runs.join(",")));
            let block = CiBlock { required: true, checks: checks.iter().map(|c| c.to_string()).collect(), runs_file: Some("runs.json".into()) };
            let got = ci_block(&Ctx { root: dir.path(), expected: Some(SHA), ci_fixture: true }, &block).unwrap();
            (got.outcome, got.reason)
        };
        let green = |n: &str, id| run(n, SHA, "completed", "success", id);
        assert_eq!(check(vec![green("CI", 1), green("Windows", 2)], &["CI", "Windows"]), (Outcome::Pass, None));
        assert_eq!(check(vec![green("CI", 1)], &["CI", "Windows"]), (Outcome::Missing, Some(f::R_CI_MISSING)));
        assert_eq!(check(vec![green("CI", 1), run("Windows", SHA, "completed", "failure", 2)], &["CI", "Windows"]), (Outcome::Fail, Some(f::R_CI_FAILED)));
        assert_eq!(check(vec![run("CI", SHA, "completed", "cancelled", 1)], &["CI"]), (Outcome::Missing, Some(f::R_CI_CANCELLED)));
        assert_eq!(check(vec![run("CI", "bbbb", "completed", "success", 1)], &["CI"]), (Outcome::Stale, Some(f::R_WRONG_REVISION)));
        let off = CiBlock { required: false, checks: vec!["CI".into()], runs_file: None };
        assert!(ci_block(&Ctx { root: dir.path(), expected: Some(SHA), ci_fixture: true }, &off).is_none());
    }

    #[test]
    fn verdict_evidence_artifact_digest_must_match() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.md", "hello");
        let digest = format!("{:x}", Sha256::digest(b"hello"));
        assert_eq!(run_it(dir.path(), &ev(&format!("artifact:a.md@{digest}"), "reviewer")).outcome, Outcome::Pass);
        let bad = run_it(dir.path(), &ev(&format!("artifact:a.md@{}", "0".repeat(64)), "reviewer"));
        assert_eq!((bad.outcome, bad.reason), (Outcome::Stale, Some(f::R_DIGEST_MISMATCH)));
        assert_eq!(run_it(dir.path(), &ev(&format!("artifact:gone.md@{digest}"), "reviewer")).reason, Some(f::R_DANGLING_EVIDENCE));
    }

    #[test]
    fn verdict_evidence_rerun_only_names_cells_in_the_store_and_never_a_command() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(cell_verify(dir.path(), "../x"), None);
        assert_eq!(cell_verify(dir.path(), "touch /tmp/x; true"), None);
        write(dir.path(), ".bee/cells/c-1.json", r#"{"id":"c-1","verify":"true"}"#);
        write(dir.path(), ".bee/cells/c-2.json", r#"{"id":"c-2"}"#);
        assert_eq!(cell_verify(dir.path(), "c-1").as_deref(), Some("true"));
        assert_eq!(cell_verify(dir.path(), "c-2"), None);
        let nope = run_it(dir.path(), &ev("rerun:missing-cell", "rerun:isolated-worktree"));
        assert_eq!(nope.reason, Some(f::R_DANGLING_EVIDENCE));
    }

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git").current_dir(dir).args(["-c", "user.email=t@t", "-c", "user.name=t"]).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn verdict_evidence_rerun_runs_the_cell_verify_in_a_detached_worktree_at_the_sha() {
        let dir = tempfile::tempdir().unwrap();
        git(dir.path(), &["init", "-q"]);
        write(dir.path(), "marker.txt", "one");
        write(dir.path(), ".bee/cells/pass.json", r#"{"verify":"test -f marker.txt && test \"$(cat marker.txt)\" = one"}"#);
        write(dir.path(), ".bee/cells/fail.json", r#"{"verify":"exit 3"}"#);
        git(dir.path(), &["add", "marker.txt"]);
        git(dir.path(), &["commit", "-q", "-m", "one"]);
        let sha = git(dir.path(), &["rev-parse", "HEAD"]);
        write(dir.path(), "marker.txt", "two");
        let ctx = Ctx { root: dir.path(), expected: Some(&sha), ci_fixture: false };
        let pass = resolve(&ctx, &crit(), Some(&ev("rerun:pass", "rerun:isolated-worktree")));
        assert_eq!(pass.outcome, Outcome::Pass);
        let fail = resolve(&ctx, &crit(), Some(&ev("rerun:fail", "rerun:isolated-worktree")));
        assert_eq!((fail.outcome, fail.reason), (Outcome::Fail, Some(f::R_RERUN_FAILED)));
        assert_eq!(fail.tests.unwrap().exit_code, 3);
        assert_eq!(git(dir.path(), &["worktree", "list"]).lines().count(), 1);
    }
}
