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
    pub(crate) bases: Result<Vec<String>, String>,
}

impl Trusted {
    pub(super) fn stamp(&self, row: &mut Value) {
        row[f::TARGET_BRANCH] = json!(self.branch);
        row[f::TARGET_COMMIT] = json!(self.commit);
        row[f::TRUSTED_BASE] = json!(self.found());
    }

    pub(crate) fn found(&self) -> &[String] {
        self.bases.as_deref().unwrap_or_default()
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

fn recorded(main: &Path, candidate: &str, default: Option<&str>) -> (BTreeSet<String>, bool) {
    let submits = store::read_rows(main, store::EVENT_FILE).into_iter().filter(|row| row[f::KIND] == "submit" && row[f::REVISION] == candidate);
    let verdicts = store::read_rows(main, f::VERDICT_FILE).into_iter().filter(|row| row[f::VERDICT][f::EXPECTED_REVISION] == candidate);
    let (mut bases, mut join) = (BTreeSet::new(), false);
    for row in submits.chain(verdicts) {
        let found: Vec<String> = row[f::TRUSTED_BASE].as_array().into_iter().flatten().filter_map(|base| base.as_str().map(str::to_string)).collect();
        join |= !found.is_empty() && (default.is_none() || row[f::TARGET_BRANCH].as_str() != default);
        bases.extend(found);
    }
    let join = join || bases.is_empty();
    (bases, join)
}

fn default_branch(main: &Path) -> Option<String> {
    let named = line(main, &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).and_then(|name| name.strip_prefix("refs/remotes/origin/").map(str::to_string));
    named.or_else(|| {
        let there = |name: &&str| [format!("refs/remotes/origin/{name}"), format!("refs/heads/{name}")].iter().any(|full| commit_of(main, full).is_some());
        ["main", "master"].into_iter().find(there).map(str::to_string)
    })
}

fn from_default(main: &Path, candidate: &str, name: &str) -> Option<Vec<String>> {
    [format!("refs/heads/{name}"), format!("refs/remotes/origin/{name}")].iter().find_map(|full| outside(main, &commit_of(main, full)?, candidate))
}

pub(crate) fn of(root: &Path, candidate: &str) -> Trusted {
    let main = match resolve_store_root_worktree(root) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => root.to_path_buf(),
    };
    let branch = line(&main, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let commit = commit_of(&main, "HEAD");
    let target = branch.clone().unwrap_or_else(|| "the detached HEAD of the main checkout".to_string());
    let bases = match (commit.as_deref(), commit_of(&main, candidate)) {
        (None, _) => Err("the HEAD of the main checkout cannot be read".to_string()),
        (_, None) => Err(format!("the commit {candidate} cannot be read")),
        (Some(head), Some(candidate)) => match forks(&main, head, &candidate) {
            None => Err(format!("git finds no common commit of the build and {target}; in a shallow clone run git fetch --unshallow")),
            Some(found) if !found.contains(&candidate) => Ok(found),
            Some(_) => {
                let default = default_branch(&main);
                let (mut bases, join) = recorded(&main, &candidate, default.as_deref());
                if let Some(name) = default.as_deref().filter(|_| join) {
                    bases.extend(from_default(&main, &candidate, name).unwrap_or_default());
                }
                if bases.is_empty() {
                    Err(format!("the build is already in {target}, no earlier submit or decide recorded its base, and the default branch of the repository, local or remote-tracking, has no commit that lacks the build; commit on a branch that is not the default branch, or build in a worktree and leave the main checkout on {target}, then submit again"))
                } else {
                    Ok(bases.into_iter().collect())
                }
            }
        },
    };
    Trusted { branch, commit, bases }
}
