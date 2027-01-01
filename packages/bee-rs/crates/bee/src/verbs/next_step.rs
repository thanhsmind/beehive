use crate::hooks::session_preamble as store;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::worktree::run_git;
use serde_json::{json, Map, Value};
use std::path::Path;

type JMap = Map<String, Value>;

const NO_TASK_PHASES: [&str; 2] = ["idle", "compounding-complete"];
const UNFINISHED: [&str; 4] = ["open", "claimed", "blocked", "parked"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Current,
    Settled,
    Unverified,
}

impl Standing {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Standing::Current => "current",
            Standing::Settled => "settled",
            Standing::Unverified => "unverified",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NextStep {
    pub(crate) text: String,
    pub(crate) source: &'static str,
    pub(crate) standing: Standing,
    pub(crate) reason: Option<String>,
    pub(crate) check: Option<String>,
    pub(crate) stored: Option<String>,
}

enum MergeWait {
    Over(String),
    Stands,
    Unproven(String),
}

fn named(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn text_of(value: Option<&Value>) -> String {
    value.filter(|v| store::truthy(v)).map(crate::jsjson::js_to_string).unwrap_or_default()
}

pub(crate) enum Scope {
    Task(JMap),
    NoTask,
    BrokenBinding(String),
}

pub(crate) fn broken_binding_line(lane: &str) -> String {
    format!("broken lane binding: session is bound to lane \"{lane}\", which is invalid, missing, or corrupt")
}

pub(crate) fn session_scope(root: &Path, session_id: Option<&str>) -> Scope {
    let pipeline = store::resolve_pipeline(root, session_id);
    if !pipeline.ok {
        return Scope::BrokenBinding(bound_lane_name(root, session_id));
    }
    let record = if pipeline.source == "lane" { Some(pipeline.record) } else { unbound_record(root) };
    match record.filter(has_task) {
        Some(record) => Scope::Task(record),
        None => Scope::NoTask,
    }
}

pub(crate) fn task_scope(root: &Path, session_id: Option<&str>) -> Option<JMap> {
    match session_scope(root, session_id) {
        Scope::Task(record) => Some(record),
        Scope::NoTask | Scope::BrokenBinding(_) => None,
    }
}

fn has_task(record: &JMap) -> bool {
    let phase = record.get("phase").and_then(Value::as_str).unwrap_or("idle");
    named(record.get("feature")).is_some() && !NO_TASK_PHASES.contains(&phase)
}

fn bound_lane_name(root: &Path, session_id: Option<&str>) -> String {
    let control = store::control_root_for(root);
    session_id
        .and_then(|sid| store::read_session(&control, sid))
        .and_then(|session| named(session.get("lane")).map(str::to_string))
        .unwrap_or_default()
}

fn unbound_record(root: &Path) -> Option<JMap> {
    let control = store::control_root_for(root);
    if let RootsWt::Go(roots) = resolve_store_root_worktree(root)
        && let Some(linked) = roots.linked.filter(|linked| linked.granted())
    {
        return Some(store::read_state(&linked.worktree_root));
    }
    crate::principles::route_is_session_owned(false, store::list_lanes(&control).len())
        .then(|| store::read_state(&control))
}

pub(crate) fn handoff_in_scope<'a>(record: &JMap, handoff: Option<&'a Value>) -> Option<&'a Value> {
    handoff.filter(|h| store::truthy(h)).filter(|h| match named(h.get("feature")) {
        Some(feature) => named(record.get("feature")) == Some(feature),
        None => true,
    })
}

pub(crate) fn resolve(root: &Path, record: &JMap, handoff: Option<&Value>) -> NextStep {
    let control = store::control_root_for(root);
    let stored = text_of(record.get("next_action"));
    let feature = named(record.get("feature"));
    let merge_ready = record.get(crate::verbs::workflow_store::merge_ready::KEY).filter(|v| store::truthy(v));

    let mut step = NextStep {
        text: stored.clone(),
        source: "record",
        standing: Standing::Current,
        reason: None,
        check: None,
        stored: None,
    };

    if let (Some(feature), Some(fact)) = (feature, merge_ready) {
        match merge_wait(&control, feature, named(fact.get("branch"))) {
            MergeWait::Over(place) => {
                return NextStep {
                    text: format!(
                        "{feature}: the merge wait is over, its commits are in {place}; the record is not closed"
                    ),
                    source: "git",
                    standing: Standing::Settled,
                    reason: None,
                    check: None,
                    stored: kept(&stored),
                };
            }
            MergeWait::Stands => {}
            MergeWait::Unproven(reason) => {
                if !branch_exists(&control, named(fact.get("branch"))) {
                    step.text = format!("needs a check: {stored} ({reason})");
                    step.standing = Standing::Unverified;
                    step.reason = Some(reason);
                    step.check = Some(format!("bee cells list --feature {feature}"));
                }
            }
        }
    }

    if let Some(handoff) = handoff_in_scope(record, handoff) {
        let handed = text_of(handoff.get("next_action"));
        if !handed.is_empty() && !stored.is_empty() && handed != stored {
            let written: String = text_of(handoff.get("written_at")).chars().take(10).collect();
            let dated = if written.is_empty() { "unknown date".to_string() } else { written };
            let why = step.reason.take().map(|r| format!(" ({r})")).unwrap_or_default();
            step.text = format!(
                "needs a check: the record says \"{stored}\"; the handoff of {dated} says \"{handed}\"{why}"
            );
            step.source = "record+handoff";
            step.standing = Standing::Unverified;
            step.reason = Some("the record and the handoff differ".to_string());
            step.check = Some("bee state handoff show".to_string());
        }
    }
    if step.standing != Standing::Current {
        step.stored = kept(&stored);
    }
    step
}

fn kept(stored: &str) -> Option<String> {
    (!stored.is_empty()).then(|| stored.to_string())
}

fn branch_exists(control: &Path, branch: Option<&str>) -> bool {
    branch.is_some_and(|branch| {
        let spec = format!("refs/heads/{branch}");
        run_git(control, &["rev-parse", "--verify", "--quiet", &spec]).status == Some(0)
    })
}

fn capped_commits(control: &Path, feature: &str) -> Result<Vec<String>, String> {
    let cells = store::list_cells_including_archive(control, Some(&json!(feature)), None);
    let mut commits = Vec::new();
    for cell in &cells {
        let id = text_of(cell.get("id"));
        let status = cell.get("status").and_then(Value::as_str).unwrap_or_default();
        if UNFINISHED.contains(&status) {
            return Err(format!("cell {id} is {status}"));
        }
        if status != "capped" {
            continue;
        }
        let commit = cell
            .get("trace")
            .and_then(|t| t.get("report"))
            .and_then(|r| r.get("commit"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|c| (7..=40).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| format!("cell {id} records no commit"))?;
        commits.push(commit.to_string());
    }
    if commits.is_empty() {
        return Err("no capped cell".to_string());
    }
    Ok(commits)
}

fn merge_wait(control: &Path, feature: &str, branch: Option<&str>) -> MergeWait {
    let commits = match capped_commits(control, feature) {
        Ok(commits) => commits,
        Err(reason) => return MergeWait::Unproven(reason),
    };
    if crate::verbs::status_full::find_unmerged_granted_worktree_for_feature(control, feature).is_some() {
        return MergeWait::Unproven("a granted worktree is not merged".to_string());
    }
    let mut args = vec!["rev-list", "--count"];
    args.extend(commits.iter().map(String::as_str));
    let waiting = branch.filter(|name| branch_exists(control, Some(name))).map(|name| format!("refs/heads/{name}"));
    args.extend(waiting.as_deref());
    args.extend(["^HEAD", "--"]);
    let out = run_git(control, &args);
    match (out.status, out.stdout.as_deref().map(str::trim)) {
        (Some(0), Some("0")) => MergeWait::Over(release_holding(control, &commits)),
        (Some(0), _) => MergeWait::Stands,
        _ => MergeWait::Unproven("git gave no answer for the commits".to_string()),
    }
}

fn release_holding(control: &Path, commits: &[String]) -> String {
    let lines = |args: &[&str]| -> Option<Vec<String>> {
        let out = run_git(control, args);
        (out.status == Some(0)).then(|| out.stdout.unwrap_or_default().lines().map(str::to_string).collect())
    };
    let mut independent = vec!["merge-base", "--independent"];
    independent.extend(commits.iter().map(String::as_str));
    let tips = lines(&independent).unwrap_or_else(|| commits.to_vec());
    let mut holding: Option<Vec<String>> = None;
    for tip in &tips {
        let tags = lines(&["tag", "--list", "v*", "--sort=v:refname", "--contains", tip]).unwrap_or_default();
        holding = Some(match holding {
            None => tags,
            Some(held) => held.into_iter().filter(|t| tags.contains(t)).collect(),
        });
    }
    holding.and_then(|tags| tags.into_iter().next()).unwrap_or_else(|| {
        lines(&["symbolic-ref", "--short", "HEAD"])
            .and_then(|names| names.into_iter().next())
            .map_or_else(|| "the checked-out commit".to_string(), |name| format!("branch {name}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const STORED: &str = "owner decides merge";

    fn git(root: &Path, args: &[&str]) -> String {
        let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"];
        all.extend_from_slice(args);
        let out = run_git(root, &all);
        assert_eq!(out.status, Some(0), "git {args:?}: {:?}", out.stderr);
        out.stdout.unwrap_or_default().trim().to_string()
    }

    fn put(root: &Path, rel: &str, value: Value) {
        let file = root.join(".bee").join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, value.to_string()).unwrap();
    }

    fn repo() -> (tempfile::TempDir, PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        git(&root, &["init", "-q", "-b", "main"]);
        git(&root, &["commit", "-q", "--allow-empty", "-m", "one"]);
        let sha = git(&root, &["rev-parse", "HEAD"]);
        git(&root, &["tag", "v1.0.0"]);
        put(&root, "onboarding.json", json!({}));
        (dir, root, sha)
    }

    fn cell(root: &Path, id: &str, status: &str, commit: Option<&str>) {
        let report = commit.map_or(json!({}), |c| json!({ "commit": c }));
        put(root, &format!("cells/{id}.json"), json!({"id": id, "feature": "a", "status": status, "trace": {"report": report}}));
    }

    fn record() -> JMap {
        let value = json!({"feature": "a", "phase": "swarming", "next_action": STORED, "merge_ready": {"branch": "wt/a"}});
        value.as_object().unwrap().clone()
    }

    #[test]
    fn a_wait_whose_commits_are_all_released_is_settled_and_drops_the_stored_text() {
        let (_dir, root, sha) = repo();
        cell(&root, "a-1", "capped", Some(&sha));
        let handoff = json!({"feature": "a", "next_action": "released"});
        let step = resolve(&root, &record(), Some(&handoff));
        assert_eq!(step.standing, Standing::Settled);
        assert!(step.text.contains("v1.0.0") && !step.text.contains(STORED), "{}", step.text);
        assert_eq!(step.stored.as_deref(), Some(STORED));
    }

    #[test]
    fn a_commit_outside_head_keeps_the_stored_wait() {
        let (_dir, root, sha) = repo();
        git(&root, &["checkout", "-q", "-b", "wt/a"]);
        git(&root, &["commit", "-q", "--allow-empty", "-m", "two"]);
        let ahead = git(&root, &["rev-parse", "HEAD"]);
        git(&root, &["checkout", "-q", "main"]);
        cell(&root, "a-1", "capped", Some(&sha));
        cell(&root, "a-2", "capped", Some(&ahead));
        let step = resolve(&root, &record(), None);
        assert_eq!((step.standing, step.text.as_str()), (Standing::Current, STORED));
        assert_eq!(step.stored, None);
    }

    #[test]
    fn missing_evidence_with_a_gone_branch_needs_a_check() {
        let (_dir, root, sha) = repo();
        cell(&root, "a-1", "capped", Some(&sha));
        cell(&root, "a-2", "capped", None);
        let step = resolve(&root, &record(), None);
        assert_eq!(step.standing, Standing::Unverified);
        assert!(step.text.starts_with("needs a check: owner decides merge"), "{}", step.text);
    }

    #[test]
    fn a_parked_cell_or_an_unknown_commit_never_settles() {
        let (_dir, root, sha) = repo();
        cell(&root, "a-1", "capped", Some(&sha));
        cell(&root, "a-2", "parked", None);
        assert_eq!(resolve(&root, &record(), None).standing, Standing::Unverified);
        cell(&root, "a-2", "capped", Some("0123456789abcdef"));
        assert_eq!(resolve(&root, &record(), None).standing, Standing::Unverified);
    }

    #[test]
    fn a_repo_with_no_git_never_settles() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "onboarding.json", json!({}));
        cell(dir.path(), "a-1", "capped", Some("0123456789abcdef"));
        assert_eq!(resolve(dir.path(), &record(), None).standing, Standing::Unverified);
    }

    #[test]
    fn a_handoff_counts_only_for_its_own_feature() {
        let dir = tempfile::tempdir().unwrap();
        let mut plain = record();
        plain.remove("merge_ready");
        let same = json!({"feature": "a", "next_action": "released", "written_at": "2027-01-01T10:00:00Z"});
        let step = resolve(dir.path(), &plain, Some(&same));
        assert_eq!((step.standing, step.source), (Standing::Unverified, "record+handoff"));
        assert!(step.text.contains(STORED) && step.text.contains("2027-01-01") && step.text.contains("released"));
        let other = json!({"feature": "b", "next_action": "released"});
        let step = resolve(dir.path(), &plain, Some(&other));
        assert_eq!((step.standing, step.text.as_str()), (Standing::Current, STORED));
    }

    #[test]
    fn only_a_session_reads_its_own_lane_and_a_broken_binding_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(root, "onboarding.json", json!({}));
        put(root, "lanes/b.json", json!({"feature": "b", "phase": "planning"}));
        put(root, "sessions/live.json", json!({"id": "live", "lane": "b", "last_seen": chrono::Utc::now().to_rfc3339()}));
        assert!(task_scope(root, None).is_none());
        assert!(task_scope(root, Some("other")).is_none());
        put(root, "sessions/torn.json", json!({"id": "torn", "lane": "gone"}));
        assert!(matches!(session_scope(root, Some("torn")), Scope::BrokenBinding(lane) if lane == "gone"));
    }

    #[test]
    fn a_task_is_a_bound_lane_or_the_only_record_and_never_a_resting_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let feature = |sid: &str| task_scope(root, Some(sid)).map(|r| text_of(r.get("feature")));
        put(root, "onboarding.json", json!({}));
        put(root, "state.json", json!({"feature": "a", "phase": "swarming"}));
        assert_eq!(feature("s1"), Some("a".to_string()));
        put(root, "lanes/b.json", json!({"feature": "b", "phase": "planning"}));
        assert_eq!(feature("s1"), None);
        put(root, "sessions/s1.json", json!({"id": "s1", "lane": "b"}));
        assert_eq!(feature("s1"), Some("b".to_string()));
        put(root, "lanes/b.json", json!({"feature": "b", "phase": "compounding-complete"}));
        assert_eq!(feature("s1"), None);
    }

    #[test]
    fn a_compacted_session_reads_the_request_of_its_own_lane_only() {
        let (_dir, root, _sha) = repo();
        put(&root, "state.json", json!({"feature": "a", "phase": "swarming"}));
        for feature in ["a", "b"] {
            put(&root, &format!("lanes/{feature}.json"), json!({"schema_version": "1.0", "feature": feature, "phase": "swarming"}));
            put(&root, &format!("intent/{feature}.json"), json!({"request": feature, "acceptance": "done"}));
        }
        put(&root, "sessions/mine.json", json!({"id": "mine", "lane": "b"}));
        put(&root, "sessions/fresh.json", json!({"id": "fresh"}));
        let request = |sid: &str| {
            crate::hooks::compaction::read_intent(&root, Some(sid)).and_then(|a| a["request"].as_str().map(str::to_string))
        };
        assert_eq!(request("mine").as_deref(), Some("b"));
        assert_eq!(request("fresh"), None);
    }

    #[test]
    fn a_settled_wait_names_the_real_branch_and_needs_the_whole_waiting_branch() {
        let (_dir, root, _sha) = repo();
        git(&root, &["checkout", "-q", "-b", "integration"]);
        git(&root, &["commit", "-q", "--allow-empty", "-m", "two"]);
        cell(&root, "a-1", "capped", Some(&git(&root, &["rev-parse", "HEAD"])));
        let step = resolve(&root, &record(), None);
        assert!(step.text.contains("in branch integration;"), "{}", step.text);
        git(&root, &["checkout", "-q", "-b", "wt/a"]);
        git(&root, &["commit", "-q", "--allow-empty", "-m", "three"]);
        git(&root, &["checkout", "-q", "integration"]);
        assert_eq!(resolve(&root, &record(), None).standing, Standing::Current);
    }
}
