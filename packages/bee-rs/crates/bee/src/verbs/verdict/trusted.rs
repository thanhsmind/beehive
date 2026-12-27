use super::fields as f;
use super::scope::{git, git_code, History};
use super::store;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) struct Trusted {
    branch: Option<String>,
    commit: Option<String>,
    pub(crate) bases: Vec<String>,
    pub(crate) missing: Option<String>,
    record: Vec<String>,
    defaults: Named,
    pub(crate) held_by_default: bool,
}

impl Trusted {
    pub(super) fn stamp(&self, row: &mut Value) {
        row[f::TARGET_BRANCH] = json!(self.branch);
        row[f::TARGET_COMMIT] = json!(self.commit);
        row[f::TRUSTED_BASE] = json!(self.record);
        row[f::DEFAULT_BASES] = json!(self.defaults);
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

type Named = BTreeMap<String, BTreeSet<String>>;

fn words(value: &Value) -> impl Iterator<Item = String> + '_ {
    value.as_array().into_iter().flatten().filter_map(|base| base.as_str().map(str::to_string))
}

fn recorded(main: &Path, candidate: &str, defaults: &[String]) -> (Named, BTreeSet<String>) {
    let submits = store::read_rows(main, store::EVENT_FILE).into_iter().filter(|row| row[f::KIND] == "submit" && row[f::REVISION] == candidate);
    let verdicts = store::read_rows(main, f::VERDICT_FILE).into_iter().filter(|row| row[f::VERDICT][f::EXPECTED_REVISION] == candidate);
    let (mut named, mut other) = (Named::new(), BTreeSet::new());
    for row in submits.chain(verdicts) {
        for name in defaults {
            let found: Vec<String> = words(&row[f::DEFAULT_BASES][name]).collect();
            if !found.is_empty() {
                named.entry(name.clone()).or_default().extend(found);
            }
        }
        match defaults.iter().find(|name| row[f::TARGET_BRANCH].as_str() == Some(name.as_str())) {
            Some(name) => {
                let found: Vec<String> = words(&row[f::TRUSTED_BASE]).collect();
                if !found.is_empty() {
                    named.entry(name.clone()).or_default().extend(found);
                }
            }
            None => other.extend(words(&row[f::TRUSTED_BASE])),
        }
    }
    (named, other)
}

struct Held {
    bases: BTreeSet<String>,
    defaults: Named,
    known: bool,
}

fn kept(main: &Path, candidate: &str, defaults: &[String]) -> Held {
    let (mut named, other) = recorded(main, candidate, defaults);
    for name in defaults {
        if (!other.is_empty() || !named.contains_key(name))
            && let Some(fresh) = from_default(main, candidate, name)
        {
            named.entry(name.clone()).or_default().extend(fresh);
        }
    }
    let known = !defaults.is_empty() && defaults.iter().all(|name| named.contains_key(name));
    let bases = named.values().flatten().cloned().chain(other).collect();
    Held { bases, defaults: named, known }
}

fn newly(main: &Path, candidate: &str, defaults: &[String]) -> Option<Held> {
    let found: Option<Named> = defaults.iter().map(|name| Some((name.clone(), from_default(main, candidate, name)?.into_iter().collect()))).collect();
    let found = found.filter(|found| !found.is_empty())?;
    Some(Held { bases: found.values().flatten().cloned().collect(), defaults: found, known: true })
}

fn there(main: &Path, name: &str) -> bool {
    local_then_origin(name).iter().any(|full| commit_of(main, full).is_some())
}

fn default_branches(main: &Path) -> Vec<String> {
    let named = line(main, &["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"]).and_then(|name| name.strip_prefix("refs/remotes/origin/").map(str::to_string));
    if let Some(name) = named {
        return vec![name];
    }
    let present: Vec<String> = ["main", "master"].into_iter().filter(|name| there(main, name)).map(str::to_string).collect();
    if present.len() > 1 && line(main, &["config", "--get", "remote.origin.url"]).is_some() {
        let tracked: Vec<String> = present.iter().filter(|name| commit_of(main, &format!("refs/remotes/origin/{name}")).is_some()).cloned().collect();
        if tracked.len() == 1 {
            return tracked;
        }
    }
    present
}

fn no_history(main: &Path, candidate: &str, name: &str) -> bool {
    let tips: Vec<String> = local_then_origin(name).iter().filter_map(|full| commit_of(main, full)).collect();
    !tips.is_empty() && tips.iter().all(|tip| git_code(main, History::AsCommitted, &["merge-base", tip, candidate]) == Some(1))
}

fn related(main: &Path, candidate: &str, defaults: Vec<String>) -> Vec<String> {
    if line(main, &["rev-parse", "--is-shallow-repository"]).as_deref() != Some("false") {
        return defaults;
    }
    let shared: Vec<String> = defaults.iter().filter(|name| !no_history(main, candidate, name)).cloned().collect();
    if shared.is_empty() { defaults } else { shared }
}

pub(crate) fn default_refs(root: &Path) -> Vec<String> {
    default_branches(root).iter().flat_map(|name| local_then_origin(name)).collect()
}

fn local_then_origin(name: &str) -> [String; 2] {
    [format!("refs/heads/{name}"), format!("refs/remotes/origin/{name}")]
}

fn from_default(main: &Path, candidate: &str, name: &str) -> Option<Vec<String>> {
    local_then_origin(name).iter().find_map(|full| outside(main, &commit_of(main, full)?, candidate))
}

fn holds(main: &Path, candidate: &str, name: &str) -> bool {
    local_then_origin(name).iter().filter_map(|full| commit_of(main, full)).any(|tip| forks(main, &tip, candidate).is_some_and(|forks| forks.iter().any(|fork| fork == candidate)))
}

pub(crate) fn default_tip(root: &Path) -> Option<String> {
    default_refs(root).iter().find_map(|full| commit_of(root, full))
}

fn lacking(holder: Option<&str>, defaults: &[String]) -> String {
    let held = holder.map(|target| format!("the build is already in {target} and ")).unwrap_or_default();
    if defaults.is_empty() {
        return format!("{held}the base of the default branch is missing: bee finds no refs/remotes/origin/HEAD and no branch main or master; a person can record the default branch of a remote with git remote set-head origin --auto; without one the build stays unverified");
    }
    let name = defaults.join(" and ");
    let way_out = if defaults.len() > 1 { "; when one of these names is an old unused branch, a person can record the default branch of the remote with git remote set-head origin --auto" } else { "" };
    format!("{held}the base of the default branch is missing: {name}, local or remote-tracking, has no commit that lacks the build and shares history with it, and no submit or decide recorded a base of {name}; a person can make a new change on a branch that is not {name}, or in a worktree, commit it, and submit that new commit; a second submit of the same build stores nothing{way_out}")
}

pub(crate) fn of(root: &Path, candidate: &str) -> Trusted {
    let main = match resolve_store_root_worktree(root) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => root.to_path_buf(),
    };
    let branch = line(&main, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let commit = commit_of(&main, "HEAD");
    let target = branch.clone().unwrap_or_else(|| "the detached HEAD of the main checkout".to_string());
    let unread = |why: String| Trusted { branch: branch.clone(), commit: commit.clone(), bases: Vec::new(), missing: Some(why), record: Vec::new(), defaults: Named::new(), held_by_default: false };
    let Some(head) = commit.as_deref() else { return unread("the HEAD of the main checkout cannot be read".to_string()) };
    let Some(candidate) = commit_of(&main, candidate) else { return unread(format!("the commit {candidate} cannot be read")) };
    let of_target = forks(&main, head, &candidate);
    let held = of_target.as_ref().is_some_and(|found| found.contains(&candidate));
    let defaults = related(&main, &candidate, default_branches(&main));
    let held_by_default = defaults.iter().any(|name| holds(&main, &candidate, name));
    let fresh = if held { None } else { newly(&main, &candidate, &defaults) };
    let found = fresh.unwrap_or_else(|| kept(&main, &candidate, &defaults));
    let missing = if of_target.is_none() {
        Some(format!("git finds no common commit of the build and {target}; in a shallow clone run git fetch --unshallow"))
    } else {
        (!found.known).then(|| lacking(held.then_some(target.as_str()), &defaults))
    };
    let mut bases = found.bases;
    bases.extend(of_target.into_iter().flatten().filter(|_| !held));
    let bases: Vec<String> = bases.into_iter().collect();
    let unrecorded = held && missing.is_some();
    let record = if unrecorded { Vec::new() } else { bases.clone() };
    let defaults = if unrecorded { Named::new() } else { found.defaults };
    Trusted { branch, commit, bases, missing, record, defaults, held_by_default }
}
