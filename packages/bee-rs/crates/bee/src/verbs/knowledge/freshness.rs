#![allow(unused_imports)]

use super::*;
use crate::verbs::reservations::{js_trim, keys_known, FlagV, Flags};
use crate::verbs::worktree::{run_git, GitOut};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const CONFIRMED: &str = "confirmed";
pub(crate) const SUSPECT: &str = "suspect";
pub(crate) const ORPHAN: &str = "orphan";
pub(crate) const UNVERIFIED: &str = "unverified";
pub(crate) const MOVED: &str = "moved";

pub(crate) struct Grade {
    pub(crate) grade: &'static str,
    pub(crate) verified_at: Option<String>,
    pub(crate) verified_commit: Option<String>,
    pub(crate) anchors: Vec<String>,
    pub(crate) changed: Vec<Changed>,
    pub(crate) reason: Option<String>,
}

pub(crate) fn bundle_root(root: &Path, feature: Option<&str>) -> PathBuf {
    crate::verbs::drivers::docs_root_for_feature(root, feature.unwrap_or(""))
        .join("docs")
        .join("knowledge")
}

pub(crate) fn command_bundle(root: &Path) -> Option<PathBuf> {
    bundle_dir(root)?;
    Some(bundle_root(root, None))
}

pub(crate) fn checkout_of(dir: &Path) -> Option<&Path> {
    dir.parent()?.parent()
}

fn string_list(bee: &Map<String, Value>, key: &str) -> Vec<String> {
    match bee.get(key) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(|s| js_trim(s).to_string()))
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn norm_anchor(anchor: &str) -> &str {
    anchor.trim_start_matches("./").trim_end_matches('/')
}

fn is_repo_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.split('/').any(|seg| seg == "..")
        && !path.contains(':')
}

fn is_sha(s: &str) -> bool {
    (7..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

fn base_grade(bee: &Map<String, Value>) -> Grade {
    Grade {
        grade: UNVERIFIED,
        verified_at: str_field(bee, "verified_at").map(str::to_string),
        verified_commit: str_field(bee, "verified_commit").map(str::to_string),
        anchors: string_list(bee, "anchors"),
        changed: Vec::new(),
        reason: None,
    }
}

fn git_unavailable(status: Option<i32>, stderr: &str) -> Option<String> {
    if status.is_none() {
        Some("git is unavailable".to_string())
    } else if stderr.contains("not a git repository") {
        Some("the checkout is not a git repository".to_string())
    } else {
        None
    }
}

fn not_ancestor_reason(vc: &str) -> String {
    format!(
        "verified_commit {} is not an ancestor of HEAD (rewritten by squash or rebase, or from another branch)",
        short(vc)
    )
}

fn unknown_reason(vc: &str) -> String {
    format!("verified_commit {} is unknown to git", short(vc))
}

struct LoggedCommit {
    hash: String,
    parents: Vec<String>,
    files: HashSet<String>,
}

fn parse_log(stdout: &str) -> Vec<LoggedCommit> {
    let mut commits: Vec<LoggedCommit> = Vec::new();
    for line in stdout.lines() {
        if let Some(head) = line.strip_prefix('\u{1}') {
            let mut ids = head.split_whitespace().map(str::to_string);
            let Some(hash) = ids.next() else { continue };
            commits.push(LoggedCommit { hash, parents: ids.collect(), files: HashSet::new() });
        } else if !line.trim().is_empty()
            && let Some(last) = commits.last_mut() {
                last.files.insert(line.trim_end().to_string());
            }
    }
    commits
}

pub(crate) fn anchor_covers(anchor: &str, path: &str) -> bool {
    let anchor = norm_anchor(anchor);
    path == anchor || path.strip_prefix(anchor).is_some_and(|rest| rest.starts_with('/'))
}

pub(crate) type GitRunner<'a> = &'a (dyn Fn(&Path, &[&str]) -> GitOut + Sync);

struct CommonBase {
    base: Option<String>,
    unbounded: bool,
}

fn common_base(
    checkout: &Path,
    run: GitRunner,
    distinct: &[String],
    dead: &mut HashMap<String, String>,
) -> CommonBase {
    let mut base: Option<String> = None;
    let mut base_is_vc = false;
    let mut unbounded = false;
    for vc in distinct {
        let Some(current) = base.clone() else {
            base = Some(vc.clone());
            base_is_vc = true;
            continue;
        };
        let result = run(checkout, &["merge-base", &current, vc]);
        let stderr = result.stderr.as_deref().unwrap_or("");
        if let Some(reason) = git_unavailable(result.status, stderr) {
            for vc in distinct {
                dead.insert(vc.clone(), reason.clone());
            }
            return CommonBase { base: None, unbounded: false };
        }
        let text = result.stdout.as_deref().unwrap_or("").trim().to_string();
        if result.status == Some(0) && is_sha(&text) {
            base = Some(text);
            base_is_vc = false;
        } else if base_is_vc && stderr.contains(&current) {
            dead.insert(current.clone(), unknown_reason(&current));
            base = Some(vc.clone());
        } else if stderr.contains(vc.as_str()) {
            dead.insert(vc.clone(), unknown_reason(vc));
        } else {
            unbounded = true;
            base = Some(vc.clone());
            base_is_vc = true;
        }
    }
    CommonBase { base, unbounded }
}

pub(crate) fn grade_bundle(checkout: &Path, concepts: &[(&str, &Map<String, Value>)]) -> BTreeMap<String, Grade> {
    grade_bundle_with(checkout, concepts, &run_git, History::whole)
}

pub(crate) fn grade_files(checkout: &Path, concepts: &[(&str, &Map<String, Value>)]) -> BTreeMap<String, Grade> {
    grade_bundle_with(checkout, concepts, &run_git, History::scoped)
}

fn grade_bundle_with(
    checkout: &Path,
    concepts: &[(&str, &Map<String, Value>)],
    run: GitRunner,
    read_history: ReadHistory,
) -> BTreeMap<String, Grade> {
    let mut out: BTreeMap<String, Grade> = BTreeMap::new();
    let mut candidates: Vec<&str> = Vec::new();
    for (rel, bee) in concepts {
        let mut grade = base_grade(bee);
        let missing: Vec<&String> = grade
            .anchors
            .iter()
            .filter(|a| !is_repo_relative(norm_anchor(a)) || !checkout.join(norm_anchor(a)).exists())
            .collect();
        if !missing.is_empty() {
            grade.grade = ORPHAN;
            grade.reason = Some(format!(
                "anchor path missing on disk: {}",
                missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            ));
        } else if grade.anchors.is_empty() {
            grade.reason = Some("no bee.anchors".to_string());
        } else if grade.verified_commit.is_none() {
            grade.reason = Some("no verified_commit".to_string());
        } else if !grade.verified_commit.as_deref().is_some_and(is_sha) {
            grade.reason = Some(format!(
                "verified_commit {} is not a commit sha",
                grade.verified_commit.as_deref().unwrap_or("")
            ));
        } else {
            candidates.push(rel);
        }
        out.insert((*rel).to_string(), grade);
    }
    if candidates.is_empty() {
        return out;
    }

    let mut effective: BTreeMap<&str, String> = candidates
        .iter()
        .map(|rel| (*rel, out[*rel].verified_commit.clone().unwrap_or_default()))
        .collect();
    recover_lost(checkout, run, &out, &mut effective);
    let history = read_history(checkout, run, &effective, &out);
    grade_pairs(checkout, run, &effective, &history, &mut out);
    out
}

const ASK_EACH_MAX: usize = 2;

fn recover_lost(checkout: &Path, run: GitRunner, grades: &BTreeMap<String, Grade>, effective: &mut BTreeMap<&str, String>) {
    let distinct: BTreeSet<&str> = effective.values().map(String::as_str).collect();
    let lost: BTreeSet<String> = if distinct.len() <= ASK_EACH_MAX {
        distinct
            .into_iter()
            .filter(|vc| run(checkout, &["merge-base", "--is-ancestor", vc, "HEAD"]).status.is_some_and(|code| code != 0))
            .map(str::to_string)
            .collect()
    } else {
        let listed = run(checkout, &["rev-list", "HEAD"]);
        if listed.status != Some(0) {
            return;
        }
        let mut ancestors: Vec<&str> = listed.stdout.as_deref().unwrap_or("").lines().collect();
        ancestors.sort_unstable();
        distinct
            .into_iter()
            .filter(|vc| {
                let at = ancestors.partition_point(|sha| sha < vc);
                !ancestors.get(at).is_some_and(|sha| sha.starts_with(vc))
            })
            .map(str::to_string)
            .collect()
    };
    for (rel, vc) in effective.iter_mut() {
        if lost.contains(vc)
            && let Some(found) = grades[*rel].verified_at.as_deref().and_then(|date| commit_on_or_before(checkout, run, date))
        {
            *vc = found;
        }
    }
}

struct History {
    commits: Vec<LoggedCommit>,
    windows: HashMap<String, Vec<usize>>,
    dead: HashMap<String, String>,
}

fn commit_on_or_before(checkout: &Path, run: GitRunner, date: &str) -> Option<String> {
    parse_iso_date(date)?;
    let before = format!("--before={date}T23:59:59");
    let result = run(checkout, &["rev-list", "-1", &before, "HEAD"]);
    let sha = result.stdout.as_deref().unwrap_or("").trim().to_string();
    (result.status == Some(0) && is_sha(&sha)).then_some(sha)
}

type ReadHistory = fn(&Path, GitRunner, &BTreeMap<&str, String>, &BTreeMap<String, Grade>) -> History;

fn scoped_window(
    checkout: &Path,
    run: GitRunner,
    vc: &str,
    effective: &BTreeMap<&str, String>,
    grades: &BTreeMap<String, Grade>,
) -> Result<Vec<LoggedCommit>, String> {
    let ancestor = run(checkout, &["merge-base", "--is-ancestor", vc, "HEAD"]);
    if ancestor.status != Some(0) {
        let reason = git_unavailable(ancestor.status, ancestor.stderr.as_deref().unwrap_or(""));
        return Err(reason.unwrap_or_else(|| {
            if ancestor.status == Some(1) { not_ancestor_reason(vc) } else { unknown_reason(vc) }
        }));
    }
    let mut paths: BTreeSet<String> = BTreeSet::new();
    for (rel, _) in effective.iter().filter(|(_, v)| *v == vc) {
        paths.insert(format!("docs/knowledge/{rel}"));
        paths.extend(grades[*rel].anchors.iter().map(|a| norm_anchor(a).to_string()));
    }
    let range = format!("{vc}..HEAD");
    let mut args = vec![
        "-c", "core.quotepath=false", "log", "--full-history", "--format=%x01%H %P", "--name-only", "-c",
        range.as_str(), "--",
    ];
    args.extend(paths.iter().map(String::as_str));
    let result = run(checkout, &args);
    if result.status != Some(0) {
        return Err(unknown_reason(vc));
    }
    Ok(parse_log(result.stdout.as_deref().unwrap_or("")))
}

impl History {
    fn scoped(
        checkout: &Path,
        run: GitRunner,
        effective: &BTreeMap<&str, String>,
        grades: &BTreeMap<String, Grade>,
    ) -> History {
        let vcs: Vec<String> = effective.values().cloned().collect::<BTreeSet<_>>().into_iter().collect();
        let read = in_parallel(&vcs, |chunk| {
            chunk.iter().map(|vc| (vc.clone(), scoped_window(checkout, run, vc, effective, grades))).collect()
        });
        let mut history = History { commits: Vec::new(), windows: HashMap::new(), dead: HashMap::new() };
        for (vc, window) in read {
            match window {
                Ok(commits) => {
                    let from = history.commits.len();
                    history.commits.extend(commits);
                    history.windows.insert(vc, (from..history.commits.len()).collect());
                }
                Err(reason) => {
                    history.dead.insert(vc, reason);
                }
            }
        }
        history
    }

    fn whole(
        checkout: &Path,
        run: GitRunner,
        effective: &BTreeMap<&str, String>,
        _: &BTreeMap<String, Grade>,
    ) -> History {
    let distinct: Vec<String> = effective.values().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let mut dead: HashMap<String, String> = HashMap::new();
    let CommonBase { base, unbounded } = common_base(checkout, run, &distinct, &mut dead);
    let live: Vec<&String> = distinct.iter().filter(|vc| !dead.contains_key(*vc)).collect();

    let mut commits: Vec<LoggedCommit> = Vec::new();
    if let (Some(base), false) = (base, live.is_empty()) {
        let exclude = format!("{base}^@");
        let mut args = vec!["-c", "core.quotepath=false", "log", "--format=%x01%H %P", "--name-only", "-c", "HEAD"];
        if !unbounded {
            args.extend(["--not", exclude.as_str()]);
        }
        let result = run(checkout, &args);
        if result.status == Some(0) {
            commits = parse_log(result.stdout.as_deref().unwrap_or(""));
        } else {
            let stderr = result.stderr.as_deref().unwrap_or("");
            for vc in &live {
                let reason = git_unavailable(result.status, stderr).unwrap_or_else(|| {
                    if live.len() == 1 {
                        unknown_reason(vc)
                    } else {
                        "git log over the verified range failed".to_string()
                    }
                });
                dead.insert((*vc).clone(), reason);
            }
        }
    }

    let index: HashMap<&str, usize> = commits.iter().enumerate().map(|(i, c)| (c.hash.as_str(), i)).collect();
    let mut windows: HashMap<String, Vec<usize>> = HashMap::new();
    for vc in &distinct {
        if dead.contains_key(vc) {
            continue;
        }
        let start = index.get(vc.as_str()).copied().or_else(|| commits.iter().position(|c| c.hash.starts_with(vc.as_str())));
        let Some(start) = start else {
            dead.insert(vc.clone(), not_ancestor_reason(vc));
            continue;
        };
        let mut reached = vec![false; commits.len()];
        let mut stack = vec![start];
        reached[start] = true;
        while let Some(i) = stack.pop() {
            for parent in &commits[i].parents {
                if let Some(&p) = index.get(parent.as_str())
                    && !reached[p] {
                        reached[p] = true;
                        stack.push(p);
                    }
            }
        }
        windows.insert(vc.clone(), (0..commits.len()).filter(|i| !reached[*i]).collect());
    }

    History { commits, windows, dead }
}
}

struct PairRead {
    anchor: String,
    own: Vec<usize>,
    edited_with_page: bool,
    dirty: bool,
}

fn grade_pairs(
    checkout: &Path,
    run: GitRunner,
    effective: &BTreeMap<&str, String>,
    history: &History,
    out: &mut BTreeMap<String, Grade>,
) {
    let dirty = run(checkout, &["-c", "core.quotepath=false", "diff", "--name-only", "--no-renames", "HEAD"]);
    let dirty: Vec<&str> = dirty.stdout.as_deref().unwrap_or("").lines().collect();

    let mut reads: BTreeMap<&str, Vec<PairRead>> = BTreeMap::new();
    let mut net_paths: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (rel, vc) in effective {
        let Some(grade) = out.get_mut(*rel) else { continue };
        if let Some(reason) = history.dead.get(vc) {
            grade.reason = Some(reason.clone());
            continue;
        }
        let concept_path = format!("docs/knowledge/{rel}");
        let mut pairs: Vec<PairRead> = Vec::new();
        for anchor in &grade.anchors {
            let mut pair = PairRead {
                anchor: anchor.clone(),
                own: Vec::new(),
                edited_with_page: false,
                dirty: dirty.iter().any(|f| anchor_covers(anchor, f)),
            };
            for &i in &history.windows[vc] {
                let files = &history.commits[i].files;
                if !files.iter().any(|f| anchor_covers(anchor, f)) {
                    continue;
                }
                if files.contains(&concept_path) {
                    pair.edited_with_page = true;
                } else {
                    pair.own.push(i);
                }
            }
            if pair.dirty || !pair.own.is_empty() {
                net_paths.entry(vc.as_str()).or_default().insert(norm_anchor(anchor).to_string());
                pairs.push(pair);
            }
        }
        reads.insert(*rel, pairs);
    }

    let net_jobs: Vec<(String, BTreeSet<String>)> =
        net_paths.into_iter().map(|(vc, paths)| (vc.to_string(), paths)).collect();
    let net = diff_words_each(checkout, run, &net_jobs);

    let mut hits: Vec<(&str, PairRead, Vec<String>)> = Vec::new();
    for (rel, pairs) in reads {
        let Some(grade) = out.get_mut(rel) else { continue };
        let empty = Words::new();
        let words = match net.get(&effective[rel]) {
            Some(Some(words)) => words,
            None if pairs.is_empty() => &empty,
            _ => {
                grade.reason = Some("git diff over the verified range failed".to_string());
                continue;
            }
        };
        grade.grade = CONFIRMED;
        let mut names: Option<BTreeSet<String>> = None;
        for pair in pairs {
            let Some(found) = words_under(words, &pair.anchor) else { continue };
            let names = names.get_or_insert_with(|| names_of_page(checkout, rel));
            let found = found.into_iter().filter(|w| names.contains(*w)).map(str::to_string).collect();
            hits.push((rel, pair, found));
        }
    }

    let mut own_commits: BTreeSet<String> = BTreeSet::new();
    let mut own_paths: BTreeSet<String> = BTreeSet::new();
    let mut dirty_paths: BTreeSet<String> = BTreeSet::new();
    for (_, pair, names) in &hits {
        if !pair.edited_with_page || names.is_empty() {
            continue;
        }
        own_commits.extend(pair.own.iter().map(|&i| history.commits[i].hash.clone()));
        own_paths.insert(norm_anchor(&pair.anchor).to_string());
        if pair.dirty {
            dirty_paths.insert(norm_anchor(&pair.anchor).to_string());
        }
    }
    let mut own = commit_words(checkout, run, &own_commits, &own_paths);
    if let Some(words) = diff_words(checkout, run, &["HEAD"], &dirty_paths) {
        own.insert("HEAD".to_string(), words);
    }

    for (rel, pair, mut names) in hits {
        let Some(grade) = out.get_mut(rel) else { continue };
        if pair.edited_with_page && !names.is_empty() {
            let revs = pair.own.iter().map(|&i| history.commits[i].hash.as_str()).chain(pair.dirty.then_some("HEAD"));
            let mine: Vec<&Words> = revs.filter_map(|rev| own.get(rev)).collect();
            names.retain(|name| {
                mine.iter()
                    .any(|words| words.iter().any(|(file, set)| set.contains(name) && anchor_covers(&pair.anchor, file)))
            });
        }
        if !names.is_empty() {
            grade.grade = SUSPECT;
        } else if grade.grade != SUSPECT {
            grade.grade = MOVED;
        }
        grade.changed.push(Changed { anchor: pair.anchor, names });
    }
}

fn names_of_page(checkout: &Path, rel: &str) -> BTreeSet<String> {
    let path = checkout.join("docs").join("knowledge").join(rel);
    match read_file_lossy(&path).map(|text| parse_frontmatter(&text)) {
        Ok(Fm::Parsed { body, .. }) => page_names(&body),
        _ => BTreeSet::new(),
    }
}

pub(crate) fn grade_concept(checkout: &Path, rel: &str, bee: &Map<String, Value>) -> Grade {
    let mut graded = grade_bundle(checkout, &[(rel, bee)]);
    graded.remove(rel).unwrap_or_else(|| base_grade(bee))
}

pub(crate) fn grade_row(path: &str, grade: &Grade) -> Value {
    let opt = |v: &Option<String>| v.as_ref().map(|s| Value::String(s.clone())).unwrap_or(Value::Null);
    json!({
        "path": path,
        "grade": grade.grade,
        "verified_at": opt(&grade.verified_at),
        "verified_commit": opt(&grade.verified_commit),
        "changed": grade.changed.iter().map(|c| c.anchor.as_str()).collect::<Vec<_>>(),
        "named": grade
            .changed
            .iter()
            .filter(|c| !c.names.is_empty())
            .map(|c| (c.anchor.clone(), json!(c.names)))
            .collect::<Map<String, Value>>(),
        "reason": opt(&grade.reason),
    })
}

pub(crate) fn freshness_counts(rows: &[(String, Grade)]) -> [usize; 5] {
    let count = |g: &str| rows.iter().filter(|(_, grade)| grade.grade == g).count();
    [count(CONFIRMED), count(SUSPECT), count(MOVED), count(ORPHAN), count(UNVERIFIED)]
}

pub(crate) fn freshness_line(rows: &[(String, Grade)]) -> String {
    let [confirmed, suspect, moved, orphan, unverified] = freshness_counts(rows);
    format!("freshness: {confirmed} confirmed, {suspect} suspect, {moved} moved, {orphan} orphan, {unverified} unverified")
}

pub(crate) fn freshness_json(rows: &[(String, Grade)]) -> Value {
    let [confirmed, suspect, moved, orphan, unverified] = freshness_counts(rows);
    json!({
        "confirmed": confirmed,
        "suspect": suspect,
        "moved": moved,
        "orphan": orphan,
        "unverified": unverified,
        "rows": rows.iter().map(|(path, grade)| grade_row(path, grade)).collect::<Vec<_>>(),
    })
}

pub(crate) fn grade_areas(checkout: &Path, concepts: &[(&str, Map<String, Value>)]) -> Vec<(String, Grade)> {
    let refs: Vec<(&str, &Map<String, Value>)> = concepts
        .iter()
        .filter(|(rel, _)| rel.starts_with("areas/"))
        .map(|(rel, bee)| (*rel, bee))
        .collect();
    grade_bundle(checkout, &refs).into_iter().collect()
}

pub(crate) fn stale_anchor_message(grade: &Grade, id: &str) -> String {
    let since = grade.verified_commit.as_deref().map(short).unwrap_or("");
    format!(
        "anchor(s) {} changed after verified_commit {since} — if the concept still holds run `bee knowledge confirm --id {id}`, otherwise edit it",
        grade
            .changed
            .iter()
            .map(|c| if c.names.is_empty() { c.anchor.clone() } else { format!("{} (names: {})", c.anchor, c.names.join(", ")) })
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub(crate) fn orphan_anchor_message(grade: &Grade) -> String {
    format!(
        "{} — fix bee.anchors (a confirm does not clear an orphan)",
        grade.reason.as_deref().unwrap_or("an anchor path is missing")
    )
}

pub(crate) struct AreaConcept {
    pub(crate) rel: String,
    pub(crate) abs: PathBuf,
    pub(crate) data: Map<String, Value>,
    pub(crate) body: String,
}

pub(crate) fn load_areas(dir: &Path) -> Option<Vec<AreaConcept>> {
    load_concepts(dir, &["areas/"])
}

fn load_concepts(dir: &Path, prefixes: &[&str]) -> Option<Vec<AreaConcept>> {
    let mut out = Vec::new();
    for rel in list_bundle_markdown(dir)? {
        if !prefixes.iter().any(|p| rel.starts_with(p)) || is_reserved_basename(rel.rsplit('/').next().unwrap_or(&rel)) {
            continue;
        }
        let abs = join_rel(dir, &rel);
        let Ok(text) = read_file_lossy(&abs) else { continue };
        if let Fm::Parsed { data, body, .. } = parse_frontmatter(&text) {
            out.push(AreaConcept { rel, abs, data, body });
        }
    }
    Some(out)
}

fn write_concept(concept: &AreaConcept) -> Result<(), String> {
    let block = emit_frontmatter(&concept.data)
        .map_err(|()| format!("{} does not re-emit canonically", concept.rel))?;
    std::fs::write(&concept.abs, format!("{block}{}", concept.body)).map_err(|e| format!("{}: {e}", concept.rel))
}

fn bee_mut(data: &mut Map<String, Value>) -> Option<&mut Map<String, Value>> {
    data.get_mut("bee").and_then(Value::as_object_mut)
}

fn body_path_candidates(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut parts = line.split('`');
        parts.next();
        while let Some(span) = parts.next() {
            if parts.next().is_none() {
                break;
            }
            let Some(candidate) = dangling_source_candidate(span) else { continue };
            let candidate = match candidate.rsplit_once(':') {
                Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head.to_string(),
                _ => candidate,
            };
            if !out.contains(&candidate) {
                out.push(candidate);
            }
        }
    }
    out
}

fn seedable(checkout: &Path, candidate: &str) -> bool {
    let norm = candidate.trim_start_matches("./");
    is_repo_relative(norm)
        && !norm.starts_with(".bee/")
        && !norm.starts_with("docs/")
        && !format!("/{norm}").contains("/generated/")
        && checkout.join(norm).exists()
}

fn baseline_commit(checkout: &Path, rel: &str) -> Option<(String, String)> {
    let path = format!("docs/knowledge/{rel}");
    let result = run_git(checkout, &["log", "-1", "--first-parent", "--format=%H%n%cs", "--", &path]);
    if result.status != Some(0) {
        return None;
    }
    let stdout = result.stdout.unwrap_or_default();
    let mut lines = stdout.lines();
    let sha = lines.next()?.trim().to_string();
    let date = lines.next()?.trim().to_string();
    (is_sha(&sha) && !date.is_empty()).then_some((sha, date))
}

pub(crate) fn run_seed_anchors(flags: Flags, json: bool, pre_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["dry-run"]) {
        return None;
    }
    let dry_run = js_bool_flag(&flags, "dry-run")?;
    let ctx = match g_prelude("knowledge seed-anchors", json, pre_json, t0)? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let dir = command_bundle(&ctx.root)?;
    let checkout = checkout_of(&dir)?.to_path_buf();
    let mut concepts = load_areas(&dir)?;

    let mut lines: Vec<String> = Vec::new();
    let mut written: Vec<Value> = Vec::new();
    let (mut zero, mut existing) = (0usize, 0usize);
    for concept in concepts.iter_mut() {
        let Some(bee) = bee_mut(&mut concept.data) else {
            zero += 1;
            continue;
        };
        if bee.contains_key("anchors") {
            existing += 1;
            continue;
        }
        let anchors: Vec<String> = body_path_candidates(&concept.body)
            .into_iter()
            .map(|c| c.trim_start_matches("./").to_string())
            .filter(|c| seedable(&checkout, c))
            .collect();
        if anchors.is_empty() {
            zero += 1;
            continue;
        }
        let count = anchors.len();
        bee.insert("anchors".into(), Value::Array(anchors.into_iter().map(Value::String).collect()));
        let mut baseline: Option<(String, String)> = None;
        if !bee.contains_key("verified_commit") && !bee.contains_key("verified_at") {
            baseline = baseline_commit(&checkout, &concept.rel);
            if let Some((sha, date)) = &baseline {
                bee.insert("verified_at".into(), Value::String(date.clone()));
                bee.insert("verified_commit".into(), Value::String(sha.clone()));
            }
        }
        if !dry_run
            && let Err(message) = write_concept(concept) {
                return Some(ctx.fail(&message));
            }
        lines.push(match &baseline {
            Some((sha, date)) => format!("{}: {count} anchor(s), baseline {} {date}", concept.rel, short(sha)),
            None => format!("{}: {count} anchor(s), no baseline commit", concept.rel),
        });
        written.push(json!({
            "path": concept.rel,
            "anchors": count,
            "verified_commit": baseline.as_ref().map(|(sha, _)| sha.clone()),
            "verified_at": baseline.as_ref().map(|(_, date)| date.clone()),
        }));
    }
    lines.push(format!(
        "seed-anchors{}: {} concept(s) {}, {zero} with zero anchors, {existing} already carry bee.anchors",
        if dry_run { " --dry-run" } else { "" },
        written.len(),
        if dry_run { "would be written" } else { "written" },
    ));
    let result = json!({
        "dry_run": dry_run,
        "written": written,
        "zero_anchors": zero,
        "already_anchored": existing,
    });
    Some(ctx.emit(&result, &lines.join("\n"), 0))
}

fn repeated_ids(toks: &[&str]) -> Vec<String> {
    let mut ids = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if toks[i] == "--id" {
            if let Some(v) = toks.get(i + 1) {
                ids.push((*v).to_string());
            }
            i += 2;
            continue;
        }
        if let Some(v) = toks[i].strip_prefix("--id=") {
            ids.push(v.to_string());
        }
        i += 1;
    }
    ids
}

pub(crate) fn confirm_targets(concepts: &[AreaConcept], ids: &[String], path: Option<&str>) -> Result<Vec<usize>, String> {
    let mut targets: Vec<usize> = Vec::new();
    if let Some(path) = path {
        for (i, concept) in concepts.iter().enumerate() {
            if string_list(&bee_of(&concept.data), "anchors").iter().any(|a| norm_anchor(a) == path) {
                targets.push(i);
            }
        }
        if targets.is_empty() {
            return Err(format!("no concept anchors {path}"));
        }
        return Ok(targets);
    }
    for id in ids {
        let found = concepts.iter().position(|c| str_field(&bee_of(&c.data), "id") == Some(id.as_str()));
        let Some(i) = found else {
            return Err(format!("no concept with bee.id {id} — bee knowledge list"));
        };
        if string_list(&bee_of(&concepts[i].data), "anchors").is_empty() {
            return Err(format!(
                "docs/knowledge/{} has no bee.anchors — run bee knowledge seed-anchors or add anchors",
                concepts[i].rel
            ));
        }
        if !targets.contains(&i) {
            targets.push(i);
        }
    }
    Ok(targets)
}

pub(crate) fn run_confirm(flags: Flags, json: bool, pre_json: bool, t0: Instant, toks: &[&str]) -> Option<ExitCode> {
    if !keys_known(&flags, &["id", "path"]) {
        return None;
    }
    let ids: Vec<String> = repeated_ids(toks).into_iter().filter(|id| !js_trim(id).is_empty()).collect();
    let path = flags.req_str("path").map(|p| norm_anchor(js_trim(p)).to_string());
    if ids.is_empty() == path.is_none() {
        return None;
    }
    let ctx = match g_prelude("knowledge confirm", json, pre_json, t0)? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let dir = command_bundle(&ctx.root)?;
    let checkout = checkout_of(&dir)?.to_path_buf();
    let mut concepts = load_concepts(&dir, &["areas/", "patterns/"])?;

    let targets = match confirm_targets(&concepts, &ids, path.as_deref()) {
        Ok(t) => t,
        Err(message) => return Some(ctx.fail(&message)),
    };

    let head = run_git(&checkout, &["rev-parse", "HEAD"]);
    let head_sha = head.stdout.as_deref().unwrap_or("").trim().to_string();
    if head.status != Some(0) || !is_sha(&head_sha) {
        return Some(ctx.fail("cannot read HEAD of this checkout — git is unavailable or the repository has no commits"));
    }
    let today = today_iso();
    let renewed = parse_iso_date(&today)
        .and_then(|d| d.checked_add_signed(chrono::Duration::days(expiry_days(&ctx.root))))
        .map(|d| d.format("%Y-%m-%d").to_string());

    for i in &targets {
        let concept = &mut concepts[*i];
        let Some(bee) = bee_mut(&mut concept.data) else {
            return Some(ctx.fail(&format!("docs/knowledge/{} has no bee map", concept.rel)));
        };
        bee.insert("verified_at".into(), Value::String(today.clone()));
        bee.insert("verified_commit".into(), Value::String(head_sha.clone()));
        if let Some(renewed) = &renewed
            && bee.contains_key("expires_at")
        {
            bee.insert("expires_at".into(), Value::String(renewed.clone()));
        }
        if let Err(message) = write_concept(concept) {
            return Some(ctx.fail(&message));
        }
    }

    let bees: Vec<(String, Map<String, Value>)> =
        targets.iter().map(|i| (concepts[*i].rel.clone(), bee_of(&concepts[*i].data))).collect();
    let refs: Vec<(&str, &Map<String, Value>)> = bees.iter().map(|(rel, bee)| (rel.as_str(), bee)).collect();
    let graded = grade_bundle(&checkout, &refs);

    let mut lines: Vec<String> = Vec::new();
    let mut rows: Vec<Value> = Vec::new();
    for (rel, bee) in &bees {
        let grade = &graded[rel];
        lines.push(if grade.grade == ORPHAN {
            format!(
                "docs/knowledge/{rel}: stamped {} but the grade stays orphan — {}",
                short(&head_sha),
                orphan_anchor_message(grade)
            )
        } else {
            format!("docs/knowledge/{rel}: confirmed at {} on {today}", short(&head_sha))
        });
        let mut row = grade_row(rel, grade);
        row["id"] = bee.get("id").cloned().unwrap_or(Value::Null);
        rows.push(row);
    }
    let result = json!({
        "verified_at": today,
        "verified_commit": head_sha,
        "confirmed": rows,
    });
    Some(ctx.emit(&result, &lines.join("\n"), 0))
}
