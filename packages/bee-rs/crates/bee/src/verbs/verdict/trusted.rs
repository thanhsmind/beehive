use super::fields as f;
use super::scope::{git, History};
use super::store;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) struct Trusted {
    branch: Option<String>,
    commit: Option<String>,
    pub(crate) bases: Vec<String>,
    pub(crate) missing: Option<String>,
    record: Vec<String>,
}

impl Trusted {
    pub(super) fn stamp(&self, row: &mut Value) {
        row[f::TARGET_BRANCH] = json!(self.branch);
        row[f::TARGET_COMMIT] = json!(self.commit);
        row[f::TRUSTED_BASE] = json!(self.record);
    }
}

fn line(main: &Path, args: &[&str]) -> Option<String> {
    let out = git(main, History::AsCommitted, args)?;
    let text = String::from_utf8_lossy(&out).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn commit_of(main: &Path, name: &str) -> Option<String> {
    line(main, &["rev-parse", "--verify", "--quiet", "--end-of-options", &format!("{name}^{{commit}}")])
}

fn forks(main: &Path, target: &str, candidate: &str) -> Option<Vec<String>> {
    let found = line(main, &["merge-base", "--all", target, candidate])?;
    Some(found.split_whitespace().map(str::to_string).collect())
}

fn outside(main: &Path, target: &str, candidate: &str) -> Option<Vec<String>> {
    forks(main, target, candidate).filter(|forks| !forks.iter().any(|fork| fork == candidate))
}

fn recorded(main: &Path, candidate: &str, default: Option<&str>) -> (BTreeSet<String>, BTreeSet<String>) {
    let submits = store::read_rows(main, store::EVENT_FILE).into_iter().filter(|row| row[f::KIND] == "submit" && row[f::REVISION] == candidate);
    let verdicts = store::read_rows(main, f::VERDICT_FILE).into_iter().filter(|row| row[f::VERDICT][f::EXPECTED_REVISION] == candidate);
    let (mut named, mut other) = (BTreeSet::new(), BTreeSet::new());
    for row in submits.chain(verdicts) {
        let names_default = default.is_some_and(|name| row[f::TARGET_BRANCH].as_str() == Some(name));
        let into = if names_default { &mut named } else { &mut other };
        into.extend(row[f::TRUSTED_BASE].as_array().into_iter().flatten().filter_map(|base| base.as_str().map(str::to_string)));
    }
    (named, other)
}

fn kept(main: &Path, candidate: &str, default: Option<&str>) -> (BTreeSet<String>, bool) {
    let (named, other) = recorded(main, candidate, default);
    let join = !other.is_empty() || named.is_empty();
    let fresh = default.filter(|_| join).and_then(|name| from_default(main, candidate, name));
    let known = !named.is_empty() || fresh.is_some();
    (named.into_iter().chain(other).chain(fresh.into_iter().flatten()).collect(), known)
}

fn default_branch(main: &Path) -> Option<String> {
    let named = line(main, &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).and_then(|name| name.strip_prefix("refs/remotes/origin/").map(str::to_string));
    named.or_else(|| {
        let there = |name: &&str| [format!("refs/remotes/origin/{name}"), format!("refs/heads/{name}")].iter().any(|full| commit_of(main, full).is_some());
        ["main", "master"].into_iter().find(there).map(str::to_string)
    })
}

fn local_then_origin(name: &str) -> [String; 2] {
    [format!("refs/heads/{name}"), format!("refs/remotes/origin/{name}")]
}

fn from_default(main: &Path, candidate: &str, name: &str) -> Option<Vec<String>> {
    local_then_origin(name).iter().find_map(|full| outside(main, &commit_of(main, full)?, candidate))
}

pub(crate) fn default_tip(root: &Path) -> Option<String> {
    local_then_origin(&default_branch(root)?).iter().find_map(|full| commit_of(root, full))
}

fn lacking(holder: Option<&str>, default: Option<&str>) -> String {
    let held = holder.map(|target| format!("the build is already in {target} and ")).unwrap_or_default();
    match default {
        None => format!("{held}the base of the default branch is missing: bee finds no refs/remotes/origin/HEAD and no branch main or master; a person can record the default branch of a remote with git remote set-head origin --auto; without one the build stays unverified"),
        Some(name) => format!("{held}the base of the default branch is missing: {name}, local or remote-tracking, has no commit that lacks the build and shares history with it, and no submit or decide recorded a base with {name} as the target; a person can commit on a branch that is not {name}, or build in a worktree while the main checkout does not hold the build, then submit again"),
    }
}

pub(crate) fn of(root: &Path, candidate: &str) -> Trusted {
    let main = match resolve_store_root_worktree(root) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => root.to_path_buf(),
    };
    let branch = line(&main, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let commit = commit_of(&main, "HEAD");
    let target = branch.clone().unwrap_or_else(|| "the detached HEAD of the main checkout".to_string());
    let unread = |why: String| Trusted { branch: branch.clone(), commit: commit.clone(), bases: Vec::new(), missing: Some(why), record: Vec::new() };
    let Some(head) = commit.as_deref() else { return unread("the HEAD of the main checkout cannot be read".to_string()) };
    let Some(candidate) = commit_of(&main, candidate) else { return unread(format!("the commit {candidate} cannot be read")) };
    let of_target = forks(&main, head, &candidate);
    let held = of_target.as_ref().is_some_and(|found| found.contains(&candidate));
    let default = default_branch(&main);
    let default = default.as_deref();
    let fresh = default.filter(|_| !held).and_then(|name| from_default(&main, &candidate, name));
    let (mut bases, known) = match fresh {
        Some(found) => (found.into_iter().collect(), true),
        None => kept(&main, &candidate, default),
    };
    let missing = if of_target.is_none() {
        Some(format!("git finds no common commit of the build and {target}; in a shallow clone run git fetch --unshallow"))
    } else {
        (!known).then(|| lacking(held.then_some(target.as_str()), default))
    };
    bases.extend(of_target.into_iter().flatten().filter(|_| !held));
    let bases: Vec<String> = bases.into_iter().collect();
    let record = if held && missing.is_some() { Vec::new() } else { bases.clone() };
    Trusted { branch, commit, bases, missing, record }
}
