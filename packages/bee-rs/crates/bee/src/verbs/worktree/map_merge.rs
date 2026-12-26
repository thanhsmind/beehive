use super::git::run_git;
use crate::verbs::verify::{merge_pages, restore, Saved};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const SKILL_NAME: &str = "verify-app";
const MAP_DIR: &str = ".bee/verify/verify-app";
const ONBOARDING: &str = ".bee/onboarding.json";

fn copy_roots(root: &Path) -> Vec<String> {
    crate::onboard::verify_copy_dirs(root).into_iter().map(|dir| format!("{dir}/{SKILL_NAME}")).collect()
}

fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

fn is_copy(roots: &[String], path: &str) -> bool {
    roots.iter().any(|dir| under(path, dir))
}

pub(crate) fn is_map_file(root: &Path, path: &str) -> bool {
    under(path, MAP_DIR) || is_copy(&copy_roots(root), path)
}

pub(crate) fn way_out(id: &str, in_merge: bool) -> String {
    let abort = if in_merge { "`git merge --abort`, " } else { "" };
    format!("Run in the MAIN checkout, in this order: {abort}`bee verify map --apply`, commit the map files that stay changed, then the same merge (`bee worktree merge --id {id}`).")
}

pub(crate) fn only_map_dirt<'a>(root: &Path, paths: impl IntoIterator<Item = &'a str>) -> bool {
    let mut paths = paths.into_iter().peekable();
    paths.peek().is_some() && paths.all(|path| path == ONBOARDING || is_map_file(root, path))
}

fn git_bytes(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = std::process::Command::new("git").args(args).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn listed(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = git_bytes(root, args).ok_or_else(|| format!("git {} failed", args.join(" ")))?;
    Ok(out.split(|b| *b == 0).filter(|row| !row.is_empty()).map(|row| String::from_utf8_lossy(row).into_owned()).collect())
}

type Stages = BTreeMap<String, [Option<String>; 3]>;

fn unmerged(root: &Path) -> Result<Stages, String> {
    let mut out = Stages::new();
    for row in listed(root, &["ls-files", "-u", "-z"])? {
        let Some((meta, path)) = row.split_once('\t') else { continue };
        let mut parts = meta.split(' ').skip(1);
        let (Some(sha), Some(stage)) = (parts.next(), parts.next().and_then(|s| s.parse::<usize>().ok())) else { continue };
        if (1..=3).contains(&stage) {
            out.entry(path.to_string()).or_default()[stage - 1] = Some(sha.to_string());
        }
    }
    Ok(out)
}

fn blob(root: &Path, sha: &str) -> Option<String> {
    String::from_utf8(git_bytes(root, &["cat-file", "blob", sha])?).ok()
}

fn merged_page(root: &Path, path: &str, stages: &[Option<String>; 3]) -> Result<String, Vec<String>> {
    let cannot = |why: &str| vec![format!("{path}: {why}")];
    let [base, ours, theirs] = stages;
    let (Some(ours), Some(theirs)) = (ours, theirs) else {
        return Err(cannot("one side deleted the file and the other changed it"));
    };
    if !path.ends_with(".md") {
        return Err(cannot("both sides changed a file that is not a page"));
    }
    let read = |sha: &String| blob(root, sha).ok_or_else(|| cannot("a version is not readable text"));
    let base = match base {
        Some(sha) => read(sha)?,
        None => String::new(),
    };
    merge_pages(&base, &read(ours)?, &read(theirs)?).map_err(|conflicts| {
        conflicts.iter().map(|c| format!("{path}: {}: main has {}, the branch has {}", c.field, c.ours, c.theirs)).collect()
    })
}

fn snapshot(root: &Path, paths: &BTreeSet<String>) -> Vec<Saved> {
    paths.iter().map(|path| Saved { path: path.clone(), before: std::fs::read(root.join(path)).ok() }).collect()
}

fn copy_files(root: &Path, roots: &[String]) -> Result<BTreeSet<String>, String> {
    let mut args = vec!["ls-files", "-z", "--cached", "--others", "--"];
    args.extend(roots.iter().map(String::as_str));
    Ok(listed(root, &args)?.into_iter().collect())
}

fn write(root: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let full = root.join(path);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    std::fs::write(&full, bytes).map_err(|e| format!("cannot write {path}: {e}"))
}

fn take_main(root: &Path, path: &str) -> Result<(), String> {
    if let Some(bytes) = git_bytes(root, &["cat-file", "blob", &format!("HEAD:{path}")]) {
        return write(root, path, &bytes);
    }
    match std::fs::remove_file(root.join(path)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("cannot remove {path}: {e}")),
        _ => Ok(()),
    }
}

fn render(root: &Path, roots: &[String]) -> Result<(), String> {
    for path in copy_files(root, roots)? {
        let tracked = run_git(root, &["ls-files", "--error-unmatch", "--", &path]).status == Some(0);
        if tracked {
            take_main(root, &path)?;
        }
    }
    let rendered = crate::onboard::render_verify(root, Some(SKILL_NAME));
    for row in &rendered.skipped {
        eprintln!("warning: the feature map was not rendered: {}", row["reason"].as_str().unwrap_or(""));
    }
    match rendered.failed.first() {
        None => Ok(()),
        Some(row) => Err(format!("cannot render {}: {}", row["path"].as_str().unwrap_or(""), row["error"].as_str().unwrap_or(""))),
    }
}

fn apply(root: &Path, pages: &BTreeMap<String, String>, conflicted: &BTreeSet<String>) -> Result<(), String> {
    let roots = copy_roots(root);
    let renders = root.join(MAP_DIR).join("SKILL.md").is_file();
    let mut touched: BTreeSet<String> = conflicted.clone();
    touched.insert(ONBOARDING.to_string());
    touched.extend(copy_files(root, &roots)?);
    let saved = snapshot(root, &touched);
    let done = (|| {
        for (path, text) in pages {
            write(root, path, text.as_bytes())?;
        }
        for path in conflicted.iter().filter(|p| *p == ONBOARDING || is_copy(&roots, p)) {
            take_main(root, path)?;
        }
        if renders {
            render(root, &roots)?;
        }
        stage(root, &roots, conflicted)
    })();
    done.map_err(|why| {
        let new: Vec<Saved> = copy_files(root, &roots).unwrap_or_default().into_iter().filter(|p| !touched.contains(p)).map(|path| Saved { path, before: None }).collect();
        let mut left = restore(root, &new);
        left.extend(restore(root, &saved));
        if left.is_empty() {
            why
        } else {
            format!("{why}; not put back: {}", left.join(", "))
        }
    })
}

fn stage(root: &Path, roots: &[String], conflicted: &BTreeSet<String>) -> Result<(), String> {
    let mut args = vec!["ls-files", "-z", "--modified", "--deleted", "--others", "--exclude-standard", "--", ONBOARDING];
    args.extend(roots.iter().map(String::as_str));
    let mut files: BTreeSet<String> = listed(root, &args)?.into_iter().collect();
    files.extend(conflicted.iter().cloned());
    if files.is_empty() {
        return Ok(());
    }
    let mut add = vec!["add", "-A", "-f", "--"];
    add.extend(files.iter().map(String::as_str));
    let out = run_git(root, &add);
    match out.status {
        Some(0) => Ok(()),
        _ => Err(format!("cannot stage the feature map: {}", out.fail_text())),
    }
}

pub(crate) fn resolve(root: &Path) -> Result<(), Vec<String>> {
    let stages = unmerged(root).map_err(|why| vec![why])?;
    if stages.is_empty() {
        return Err(Vec::new());
    }
    let roots = copy_roots(root);
    let mut pages = BTreeMap::new();
    let mut differs = Vec::new();
    let mut foreign = false;
    for (path, versions) in &stages {
        if under(path, MAP_DIR) {
            match merged_page(root, path, versions) {
                Ok(text) => {
                    pages.insert(path.clone(), text);
                }
                Err(rows) => differs.extend(rows),
            }
        } else if path != ONBOARDING && !is_copy(&roots, path) {
            foreign = true;
        }
    }
    if foreign || !differs.is_empty() {
        return Err(differs);
    }
    apply(root, &pages, &stages.into_keys().collect()).map_err(|why| vec![why])
}

pub(crate) fn render_clean(root: &Path) {
    let changed = run_git(root, &["diff", "--cached", "--quiet", "HEAD", "--", MAP_DIR]).status == Some(1);
    if changed && let Err(why) = apply(root, &BTreeMap::new(), &BTreeSet::new()) {
        eprintln!("warning: the merged feature map is not rendered; run \"bee onboard --verify-only --apply\" in main: {why}");
    }
}
