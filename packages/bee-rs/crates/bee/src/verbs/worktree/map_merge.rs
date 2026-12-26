use super::git::{run_git, run_git_stdin};
use crate::verbs::verify::{complete_writes, merge_pages, swap_present, swap_put, swap_take, undo, Put, Saved};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

const SKILL_NAME: &str = "verify-app";
pub(super) const MAP_DIR: &str = ".bee/verify/verify-app";
pub(super) const ONBOARDING: &str = ".bee/onboarding.json";

fn declared_dirs(root: &Path) -> Vec<String> {
    crate::onboard::verify_copy_dirs(root).into_iter().map(|dir| format!("{dir}/{SKILL_NAME}")).collect()
}

fn real_dir(root: &Path, dir: &str) -> String {
    let found = || {
        let (parent, name) = dir.rsplit_once('/')?;
        let mut at = root.join(parent);
        let mut missing = Vec::new();
        while !at.exists() {
            missing.push(at.file_name()?.to_owned());
            at.pop();
        }
        let mut inside = crate::path_identity::relative_to(&at.canonicalize().ok()?, root)?;
        inside.extend(missing.into_iter().rev());
        inside.push(name);
        let parts: Option<Vec<&str>> = inside.components().map(|part| part.as_os_str().to_str()).collect();
        parts.filter(|parts| parts.first() != Some(&".bee")).map(|parts| parts.join("/"))
    };
    found().unwrap_or_else(|| dir.to_string())
}

fn moved(path: &str, from: &str, to: &str) -> Option<String> {
    under(path, from).then(|| format!("{to}{}", &path[from.len()..]))
}

fn real_path(root: &Path, path: &str) -> String {
    declared_dirs(root).iter().find_map(|dir| moved(path, dir, &real_dir(root, dir))).unwrap_or_else(|| path.to_string())
}

pub(super) fn linked(root: &Path, path: &str) -> bool {
    let mut at = root.to_path_buf();
    Path::new(path).components().any(|part| {
        at.push(part);
        std::fs::symlink_metadata(&at).is_ok_and(|meta| meta.is_symlink())
    })
}

pub(super) fn real_dirs(root: &Path) -> Vec<String> {
    let mut dirs: Vec<String> = declared_dirs(root).iter().map(|dir| real_dir(root, dir)).collect();
    dirs.sort();
    dirs.dedup();
    dirs
}

pub(super) fn copy_roots(root: &Path) -> Vec<String> {
    let declared = declared_dirs(root);
    let tracked = |dir: &String| {
        let parent = dir.rsplit_once('/').map_or(".", |(parent, _)| parent);
        listed(root, &["--literal-pathspecs", "ls-files", "-z", "--", parent]).is_ok_and(|files| !files.is_empty())
    };
    real_dirs(root).into_iter().filter(|dir| declared.contains(dir) || tracked(dir)).collect()
}

pub(super) fn copy_texts(root: &Path, path: &str, source: &[u8]) -> Vec<Vec<u8>> {
    let mut texts: Vec<Vec<u8>> = declared_dirs(root)
        .iter()
        .filter_map(|dir| moved(path, &real_dir(root, dir), dir))
        .map(|shown| crate::onboard::verify_copy_bytes(root, &shown, source))
        .collect();
    if texts.is_empty() {
        texts.push(crate::onboard::verify_copy_bytes(root, path, source));
    }
    texts
}

pub(super) fn ledger_dirs(root: &Path) -> Vec<(String, String)> {
    declared_dirs(root).into_iter().map(|dir| {
        let real = real_dir(root, &dir);
        (dir, real)
    }).collect()
}

pub(super) fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))
}

pub(super) fn is_copy(roots: &[String], path: &str) -> bool {
    roots.iter().any(|dir| under(path, dir))
}

pub(super) fn source_of(roots: &[String], path: &str) -> Option<String> {
    roots.iter().find(|dir| under(path, dir)).map(|dir| format!("{MAP_DIR}{}", &path[dir.len()..]))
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

fn present(root: &Path, path: &str) -> Result<Option<Vec<u8>>, String> {
    swap_present(&root.join(path)).map_err(|e| format!("cannot read {path}: {e}"))
}

pub(super) fn checked_out(root: &Path, spec: &str) -> Option<Vec<u8>> {
    git_bytes(root, &["cat-file", "--filters", spec])
}

#[derive(Clone)]
pub(super) struct Entry {
    pub(super) mode: String,
    pub(super) sha: String,
}

fn entries(root: &Path, args: &[&str], roots: &[String]) -> Result<BTreeMap<String, Entry>, String> {
    let mut all = args.to_vec();
    all.extend(["--", MAP_DIR, ONBOARDING]);
    all.extend(roots.iter().map(String::as_str));
    let tree = args[0] == "ls-tree";
    let mut out = BTreeMap::new();
    for row in listed(root, &all)? {
        let Some((meta, path)) = row.split_once('\t') else { continue };
        let parts: Vec<&str> = meta.split(' ').collect();
        let (Some(mode), Some(sha)) = (parts.first(), parts.get(if tree { 2 } else { 1 })) else { continue };
        out.insert(path.to_string(), Entry { mode: (*mode).to_string(), sha: (*sha).to_string() });
    }
    Ok(out)
}

fn merge_tree(root: &Path, branch: &str) -> Option<String> {
    let out = std::process::Command::new("git").args(["merge-tree", "--write-tree", "HEAD", branch]).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    matches!(out.status.code(), Some(0 | 1)).then(|| String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or_default().to_string())
}

struct View<'a> {
    root: &'a Path,
    roots: Vec<String>,
    merged: Option<String>,
    head: BTreeMap<String, Entry>,
    index: BTreeMap<String, Entry>,
}

impl<'a> View<'a> {
    fn new(root: &'a Path, branch: &str) -> Result<View<'a>, String> {
        let roots = copy_roots(root);
        let head = entries(root, &["ls-tree", "-r", "-z", "HEAD"], &roots)?;
        let index = entries(root, &["ls-files", "-s", "-z"], &roots)?;
        Ok(View { root, roots, merged: merge_tree(root, branch), head, index })
    }

    fn head_text(&self, path: &str) -> Option<Vec<u8>> {
        self.head.contains_key(path).then(|| checked_out(self.root, &format!("HEAD:{path}"))).flatten()
    }

    fn git_wrote(&self, path: &str) -> Option<Vec<u8>> {
        checked_out(self.root, &format!("{}:{path}", self.merged.as_deref()?))
    }

    fn knows(&self, path: &str, text: &[u8]) -> bool {
        let text = Some(text);
        self.head_text(path).as_deref() == text || self.git_wrote(path).as_deref() == text || checked_out(self.root, &format!(":0:{path}")).as_deref() == text
    }

    fn tracked(&self, path: &str) -> bool {
        self.head.contains_key(path) || self.index.contains_key(path)
    }
}

#[derive(Default)]
struct Ours {
    before: BTreeMap<String, Option<Vec<u8>>>,
    wrote: BTreeMap<String, Vec<u8>>,
    kept: BTreeSet<String>,
    moved: Vec<String>,
}

fn has_markers(text: &[u8]) -> bool {
    [b"<<<<<<< ", b">>>>>>> "].iter().all(|mark| text.split(|b| *b == b'\n').any(|line| line.starts_with(*mark)))
}

impl Ours {
    fn note(&mut self, path: &str, before: Option<Vec<u8>>, after: Option<Vec<u8>>) {
        self.before.entry(path.to_string()).or_insert(before);
        match after {
            Some(bytes) => self.wrote.insert(path.to_string(), bytes),
            None => self.wrote.remove(path),
        };
    }

    fn put(&mut self, root: &Path, path: &str, bytes: &[u8], over: Option<Vec<u8>>) -> Result<bool, String> {
        match swap_put(root, path, bytes, over.as_deref(), &mut Vec::new()) {
            Put::Written => {
                self.note(path, over, Some(bytes.to_vec()));
                Ok(true)
            }
            Put::Moved => Ok(false),
            Put::Failed(why) => Err(why),
        }
    }

    fn keep(&mut self, path: &str) {
        if self.kept.insert(path.to_string()) {
            eprintln!("warning: {path} has edits bee did not write, so bee did not write over it; the text stays in the file");
        }
    }

    fn take_main(&mut self, view: &View<'_>, path: &str) -> Result<(), String> {
        if linked(view.root, path) {
            return Ok(());
        }
        let now = present(view.root, path)?;
        let head = view.head_text(path);
        if now == head {
            return Ok(());
        }
        let mut aside = None;
        if let Some(foreign) = now.as_deref().filter(|now| !view.knows(path, now)) {
            let copy = has_markers(foreign).then(|| copy_aside(view.root, path, foreign).ok()).flatten();
            let Some(copy) = copy else {
                self.keep(path);
                return Ok(());
            };
            aside = Some(format!("{path} had text bee did not write between merge markers: that text is in {}, and {path} is the version of main again.", copy.display()));
        }
        match head {
            Some(bytes) => {
                if !self.put(view.root, path, &bytes, now)? {
                    self.keep(path);
                    return Ok(());
                }
            }
            None => match swap_take(view.root, path, now.as_deref().unwrap_or_default()) {
                Ok(()) => self.note(path, now, None),
                Err(_) => {
                    self.keep(path);
                    return Ok(());
                }
            },
        }
        if let Some(note) = aside {
            eprintln!("warning: {note}");
            self.moved.push(note);
        }
        Ok(())
    }

    fn undo(self, root: &Path) -> Vec<String> {
        let saved = self.before.into_iter().map(|(path, before)| Saved { path, before }).collect();
        undo(root, saved, &self.wrote)
    }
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

pub(super) fn merged_page(root: &Path, path: &str, stages: &[Option<String>; 3]) -> Result<String, Vec<String>> {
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

fn render(view: &View<'_>, ours: &mut Ours) -> Result<(), String> {
    let onboarding = present(view.root, ONBOARDING)?;
    let rendered = crate::onboard::render_verify(view.root, Some(SKILL_NAME), &|path, now| {
        let path = real_path(view.root, path);
        !view.tracked(&path) || view.head_text(&path).as_deref() == Some(now)
    });
    for (file, bytes) in rendered.wrote {
        ours.note(&real_path(view.root, &file.path), file.before, Some(bytes));
    }
    let after = present(view.root, ONBOARDING)?;
    if after != onboarding {
        ours.note(ONBOARDING, onboarding, after);
    }
    for row in &rendered.skipped {
        eprintln!("warning: the feature map was not rendered: {}", row["reason"].as_str().unwrap_or(""));
    }
    match rendered.failed.first() {
        None => Ok(()),
        Some(row) => Err(format!("cannot render {}: {}", row["path"].as_str().unwrap_or(""), row["error"].as_str().unwrap_or(""))),
    }
}

pub(super) type Changes = Vec<(String, Option<Entry>)>;

pub(super) fn index_write(root: &Path, changes: &Changes) -> Result<(), String> {
    if changes.is_empty() {
        return Ok(());
    }
    let head = git_bytes(root, &["rev-parse", "HEAD"]).ok_or("cannot stage the feature map: no HEAD")?;
    let none = "0".repeat(head.trim_ascii_end().len());
    let mut input = Vec::new();
    for (path, entry) in changes {
        input.extend_from_slice(format!("0 {none}\t{path}\0").as_bytes());
        if let Some(entry) = entry {
            input.extend_from_slice(format!("{} {}\t{path}\0", entry.mode, entry.sha).as_bytes());
        }
    }
    let out = run_git_stdin(root, &["update-index", "-z", "--index-info"], &input);
    if out.status != Some(0) {
        return Err(format!("cannot stage the feature map: {}", out.fail_text()));
    }
    refresh(root);
    Ok(())
}

pub(crate) fn refresh(root: &Path) {
    run_git(root, &["update-index", "-q", "--refresh"]);
}

fn to_head<'p>(view: &View<'_>, paths: impl IntoIterator<Item = &'p String>) -> Result<(), String> {
    let changes = paths.into_iter().map(|path| (path.clone(), view.head.get(path).cloned())).collect();
    index_write(view.root, &changes)
}

fn hashed(root: &Path, path: &str, bytes: &[u8]) -> Result<String, String> {
    let as_path = format!("--path={path}");
    let out = run_git_stdin(root, &["hash-object", "-w", "--stdin", &as_path], bytes);
    match out.status {
        Some(0) => Ok(out.stdout.unwrap_or_default().trim().to_string()),
        _ => Err(format!("cannot stage the feature map: {}", out.fail_text())),
    }
}

enum Staged {
    Main,
    Text(Vec<u8>),
}

fn staged_text(view: &View<'_>, path: &str, pages: &BTreeMap<String, String>, ours: &Ours) -> Result<Staged, String> {
    if let Some(text) = pages.get(path) {
        return Ok(Staged::Text(text.as_bytes().to_vec()));
    }
    if path == ONBOARDING {
        let now = present(view.root, path)?;
        return Ok(match now {
            Some(now) if !ours.kept.contains(path) => Staged::Text(now),
            _ => Staged::Main,
        });
    }
    let committed = |source: String| pages.get(&source).map(|text| text.as_bytes().to_vec()).or_else(|| checked_out(view.root, &format!(":0:{source}")));
    let Some(source) = source_of(&view.roots, path).and_then(committed) else {
        return Ok(Staged::Main);
    };
    let mut wants = copy_texts(view.root, path, &source);
    let written = ours.wrote.get(path);
    if written.is_some_and(|bytes| !wants.contains(bytes)) {
        eprintln!("warning: {path} was rendered from text that is not committed; that text stays in the file and is not in the merge commit");
    }
    let shown = match written {
        Some(bytes) => Some(bytes.clone()),
        None => present(view.root, path)?,
    };
    let held = wants.iter().position(|want| Some(want) == shown.as_ref());
    Ok(match held.or(written.map(|_| 0)) {
        Some(at) => Staged::Text(wants.swap_remove(at)),
        None => Staged::Main,
    })
}

fn stage(view: &View<'_>, pages: &BTreeMap<String, String>, conflicted: &BTreeSet<String>, renders: bool, ours: &Ours) -> Result<(), String> {
    let mut files = conflicted.clone();
    if renders {
        files.extend(view.head.keys().chain(view.index.keys()).chain(ours.wrote.keys()).filter(|p| is_copy(&view.roots, p)).cloned());
    }
    if renders {
        let mut others = vec!["ls-files", "-z", "--others", "--exclude-standard", "--"];
        others.extend(view.roots.iter().map(String::as_str));
        files.extend(listed(view.root, &others)?);
    }
    if ours.wrote.contains_key(ONBOARDING) {
        files.insert(ONBOARDING.to_string());
    }
    let mut changes = Changes::new();
    for path in &files {
        if linked(view.root, path) {
            continue;
        }
        if !view.tracked(path) && !conflicted.contains(path) && run_git(view.root, &["check-ignore", "-q", "--", path]).status == Some(0) {
            continue;
        }
        let main = view.head.get(path);
        match staged_text(view, path, pages, ours)? {
            Staged::Main => changes.push((path.clone(), main.cloned())),
            Staged::Text(bytes) => {
                let mode = view.index.get(path).or(main).map_or("100644", |entry| entry.mode.as_str()).to_string();
                let entry = Entry { mode, sha: hashed(view.root, path, &bytes)? };
                changes.push((path.clone(), Some(entry)));
            }
        }
    }
    index_write(view.root, &changes)
}

fn apply(root: &Path, branch: &str, pages: &BTreeMap<String, String>, conflicted: &BTreeSet<String>) -> Result<(), String> {
    complete_writes(root)?;
    let view = View::new(root, branch)?;
    let renders = root.join(MAP_DIR).join("SKILL.md").is_file();
    let mut ours = Ours::default();
    let done = (|| {
        for (path, text) in pages {
            let edited = || format!("{path}: it has edits bee did not write, so bee did not merge it");
            let now = present(root, path)?;
            if now != view.git_wrote(path) {
                return Err(edited());
            }
            if !ours.put(root, path, text.as_bytes(), now)? {
                return Err(edited());
            }
        }
        let copies = view.index.keys().chain(conflicted).filter(|p| *p == ONBOARDING || is_copy(&view.roots, p));
        to_head(&view, copies.filter(|p| renders || conflicted.contains(*p)).collect::<BTreeSet<_>>())?;
        for path in conflicted.iter().filter(|p| *p == ONBOARDING || is_copy(&view.roots, p)) {
            ours.take_main(&view, path)?;
        }
        if renders {
            for path in view.index.keys().filter(|p| is_copy(&view.roots, p)) {
                ours.take_main(&view, path)?;
            }
            render(&view, &mut ours)?;
        }
        stage(&view, pages, conflicted, renders, &ours)
    })();
    done.map_err(|why| {
        let mut left = ours.undo(root);
        if conflicted.is_empty() {
            let copies = view.index.iter().filter(|(p, _)| is_copy(&view.roots, p)).map(|(p, entry)| (p.clone(), Some(entry.clone()))).collect();
            left.extend(index_write(root, &copies).err());
        }
        if left.is_empty() {
            why
        } else {
            format!("{why}; not put back: {}", left.join(", "))
        }
    })
}

pub(crate) fn resolve(root: &Path, branch: &str) -> Result<(), Vec<String>> {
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
    apply(root, branch, &pages, &stages.into_keys().collect()).map_err(|why| vec![why])
}

pub(crate) fn render_clean(root: &Path, branch: &str) {
    let changed = run_git(root, &["diff", "--cached", "--quiet", "HEAD", "--", MAP_DIR]).status == Some(1);
    if changed && let Err(why) = apply(root, branch, &BTreeMap::new(), &BTreeSet::new()) {
        eprintln!("warning: the merged feature map is not rendered; run \"bee onboard --verify-only --apply\" in main: {why}");
    }
}

fn merge_paths(view: &View<'_>) -> Result<BTreeSet<String>, String> {
    let mut paths: BTreeSet<String> = unmerged(view.root)?.into_keys().collect();
    paths.extend(listed(view.root, &["diff", "--cached", "--name-only", "--no-renames", "-z", "HEAD", "--"])?);
    paths.retain(|p| p == ONBOARDING || under(p, MAP_DIR) || is_copy(&view.roots, p));
    Ok(paths)
}

#[derive(Default)]
pub(crate) struct Aborted {
    pub(crate) kept: Vec<String>,
    pub(crate) moved: Vec<String>,
}

fn release(root: &Path, branch: &str) -> Result<Aborted, String> {
    let view = View::new(root, branch)?;
    let paths = merge_paths(&view)?;
    let mut ours = Ours::default();
    for path in &paths {
        ours.take_main(&view, path)?;
    }
    to_head(&view, &paths)?;
    let mut kept = BTreeSet::new();
    for path in paths {
        if present(root, &path)? != view.head_text(&path) {
            kept.insert(path);
        }
    }
    let mut args = vec!["diff", "--name-only", "--no-renames", "-z", "HEAD", "--", MAP_DIR, ONBOARDING];
    args.extend(view.roots.iter().map(String::as_str));
    kept.extend(listed(root, &args)?);
    Ok(Aborted { kept: kept.into_iter().collect(), moved: ours.moved })
}

pub(crate) fn abort(root: &Path, branch: &str) -> Aborted {
    let merging = run_git(root, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).status == Some(0);
    let released = if merging { release(root, branch) } else { Ok(Aborted::default()) };
    match released {
        Ok(released) => {
            let _ = std::process::Command::new("git").args(["merge", "--abort"]).current_dir(root).stdin(crate::integration_queue::child_stdin()).output();
            released
        }
        Err(why) => {
            eprintln!("warning: the merge is not aborted, because bee could not make sure that the abort keeps the text of the feature map: {why}");
            Aborted::default()
        }
    }
}

fn copy_aside(root: &Path, path: &str, text: &[u8]) -> std::io::Result<PathBuf> {
    let dir = root.join(".bee").join("tmp");
    std::fs::create_dir_all(&dir)?;
    let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let mut number = 0;
    loop {
        let to = dir.join(format!("map-kept-{}-{number}-{name}", std::process::id()));
        match std::fs::File::options().write(true).create_new(true).open(&to) {
            Ok(mut file) => return file.write_all(text).and_then(|()| file.sync_all()).map(|()| to),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

pub(crate) fn save_edits(root: &Path, branch: &str) -> String {
    let Ok(view) = View::new(root, branch) else { return String::new() };
    let mut saved = Vec::new();
    for path in merge_paths(&view).unwrap_or_default() {
        let Ok(Some(now)) = present(root, &path) else { continue };
        if view.knows(&path, &now) {
            continue;
        }
        match copy_aside(root, &path, &now) {
            Ok(to) => saved.push(format!("{path} (copy in {})", to.display())),
            Err(e) => saved.push(format!("{path} (no copy could be made: {e}; copy it yourself)")),
        }
    }
    if saved.is_empty() {
        return String::new();
    }
    format!("These files have text bee did not write: {}. `git merge --abort` writes over a file in conflict, and stops at another changed file until you run `git checkout -- <file>`; the copy keeps the text. ", saved.join(", "))
}
