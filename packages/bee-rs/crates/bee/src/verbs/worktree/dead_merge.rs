use super::map_merge::{self, checked_out, copy_roots, copy_texts, is_copy, ledger_dirs, real_dirs, source_of, under, Entry, MAP_DIR, ONBOARDING};
use super::git::run_git;
use crate::verbs::verify::{complete_writes, swap_put, swap_take, swap_unopened, Put};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const RECORD: &str = "bee-merge.json";
const OWNER_WAIT: Duration = Duration::from_secs(3);
const OWNER_POLL: Duration = Duration::from_millis(50);
const CLOCK_SLACK: Duration = Duration::from_secs(2);
const EXECUTABLE: &str = "100755";

pub(crate) struct Recording {
    path: PathBuf,
    token: String,
}

impl Recording {
    pub(crate) fn mark(&self, message: &str) -> String {
        format!("{message}\n\n{}", mark(&self.token))
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if read(&self.path).is_some_and(|record| record.token == self.token) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

struct Record {
    token: String,
    seq: f64,
    branch: String,
    head: String,
    theirs: String,
}

fn mark(token: &str) -> String {
    format!("bee-merge: {token}")
}

fn read(path: &Path) -> Option<Record> {
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
    Some(Record { token: text("token")?, seq: value.get("seq")?.as_f64()?, branch: text("branch")?, head: text("head")?, theirs: text("theirs")? })
}

fn rev(root: &Path, spec: &str) -> Option<String> {
    let out = run_git(root, &["rev-parse", "-q", "--verify", spec]);
    (out.status == Some(0)).then(|| out.stdout.unwrap_or_default().trim().to_string())
}

pub(crate) fn begin(git_dir: &Path, seq: f64, branch: &str, root: &Path, head: &str) -> Result<Recording, String> {
    let theirs = rev(root, &format!("refs/heads/{branch}")).ok_or_else(|| format!("git does not name the commit of {branch}"))?;
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let token = format!("{seq}-{}-{nanos}", std::process::id());
    let path = git_dir.join(RECORD);
    let value = json!({"token": token, "seq": seq, "branch": branch, "head": head, "theirs": theirs});
    crate::fsutil::write_json_atomic(&path, &value).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(Recording { path, token })
}

fn owner_is_gone(control_root: &Path, seq: f64) -> bool {
    let until = Instant::now() + OWNER_WAIT;
    loop {
        if crate::integration_queue::request_is_gone(control_root, seq) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(OWNER_POLL);
    }
}

fn dead_index_lock(git_dir: &Path, since: SystemTime) -> Option<bool> {
    let lock = git_dir.join("index.lock");
    let meta = match std::fs::symlink_metadata(&lock) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        other => other.ok()?,
    };
    if !meta.is_file() || meta.modified().ok()? + CLOCK_SLACK < since || !swap_unopened(&lock) {
        return None;
    }
    let whole = meta.len() > 0
        && std::process::Command::new("git")
            .args(["ls-files", "-s"])
            .env("GIT_INDEX_FILE", &lock)
            .current_dir(git_dir.parent()?)
            .stdin(std::process::Stdio::null())
            .output()
            .is_ok_and(|out| out.status.success());
    (!whole).then_some(true)
}

fn nul_rows(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let out = std::process::Command::new("git").args(args).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    out.status.success().then(|| out.stdout.split(|b| *b == 0).filter(|row| !row.is_empty()).map(|row| String::from_utf8_lossy(row).into_owned()).collect())
}

struct Merged {
    tree: String,
    conflicts: BTreeMap<String, [Option<(String, String)>; 3]>,
}

fn merged(root: &Path, branch: &str) -> Option<Merged> {
    let out = std::process::Command::new("git").args(["merge-tree", "--write-tree", "-z", "HEAD", branch]).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    if !matches!(out.status.code(), Some(0 | 1)) {
        return None;
    }
    let mut rows = out.stdout.split(|b| *b == 0);
    let tree = String::from_utf8_lossy(rows.next()?).into_owned();
    let mut conflicts: BTreeMap<String, [Option<(String, String)>; 3]> = BTreeMap::new();
    for row in rows.take_while(|row| !row.is_empty()) {
        let row = String::from_utf8_lossy(row);
        let Some((meta, path)) = row.split_once('\t') else { continue };
        let parts: Vec<&str> = meta.split(' ').collect();
        let [mode, sha, stage] = parts[..] else { continue };
        let stage = stage.parse::<usize>().ok().filter(|s| (1..=3).contains(s))?;
        conflicts.entry(path.to_string()).or_default()[stage - 1] = Some((mode.to_string(), sha.to_string()));
    }
    Some(Merged { tree, conflicts })
}

fn listing(root: &Path, args: &[&str], paths: &BTreeSet<String>) -> Option<BTreeMap<String, Vec<Entry>>> {
    let mut all = vec!["--literal-pathspecs"];
    all.extend_from_slice(args);
    all.push("--");
    all.extend(paths.iter().map(String::as_str));
    let tree = args[0] == "ls-tree";
    let mut out: BTreeMap<String, Vec<Entry>> = BTreeMap::new();
    for row in nul_rows(root, &all)? {
        let (meta, path) = row.split_once('\t')?;
        let parts: Vec<&str> = meta.split(' ').collect();
        let sha = parts.get(if tree { 2 } else { 1 })?;
        out.entry(path.to_string()).or_default().push(Entry { mode: (*parts.first()?).to_string(), sha: (*sha).to_string() });
    }
    Some(out)
}

struct Proof<'a> {
    root: &'a Path,
    roots: Vec<String>,
    merged: Merged,
    head: BTreeMap<String, Vec<Entry>>,
    theirs: BTreeMap<String, Vec<Entry>>,
}

impl Proof<'_> {
    fn head_text(&self, path: &str) -> Option<Vec<u8>> {
        checked_out(self.root, &format!("HEAD:{path}"))
    }

    fn git_text(&self, path: &str) -> Option<Vec<u8>> {
        checked_out(self.root, &format!("{}:{path}", self.merged.tree))
    }

    fn bee_page(&self, path: &str) -> Option<Vec<u8>> {
        if !under(path, MAP_DIR) {
            return None;
        }
        let stages = self.merged.conflicts.get(path)?.clone().map(|stage| stage.map(|(_, sha)| sha));
        map_merge::merged_page(self.root, path, &stages).ok().map(String::into_bytes)
    }

    fn texts(&self, path: &str) -> Vec<Vec<u8>> {
        let mut out: Vec<Vec<u8>> = [self.head_text(path), self.git_text(path), self.bee_page(path)].into_iter().flatten().collect();
        if let Some(source) = source_of(&self.roots, path) {
            let pages = [self.head_text(&source), self.git_text(&source), self.bee_page(&source)];
            out.extend(pages.into_iter().flatten().flat_map(|page| copy_texts(self.root, path, &page)));
        }
        out
    }

    fn before(&self, path: &str) -> Option<Vec<u8>> {
        self.head_text(path).or_else(|| {
            let page = self.head_text(&source_of(&self.roots, path)?)?;
            copy_texts(self.root, path, &page).into_iter().next()
        })
    }

    fn ledger_holds(&self, text: &[u8]) -> bool {
        if [self.head_text(ONBOARDING), self.git_text(ONBOARDING)].iter().any(|known| known.as_deref() == Some(text)) {
            return true;
        }
        let Ok(now) = serde_json::from_slice::<Value>(text) else { return false };
        if format!("{}\n", crate::jsjson::stringify_pretty(&now)).as_bytes() != text {
            return false;
        }
        [self.head_text(ONBOARDING), self.git_text(ONBOARDING)].into_iter().flatten().any(|base| {
            let Ok(mut base) = serde_json::from_slice::<Value>(&base) else { return false };
            let mut now = now.clone();
            ledger_dirs(self.root).iter().all(|(dir, real)| {
                let theirs = take_ledger(&mut base, dir);
                take_ledger(&mut now, dir).iter().all(|(file, hash)| {
                    let copy = format!("{real}/{file}");
                    theirs.get(file) == Some(hash) || self.texts(&copy).iter().any(|text| hash.as_str() == Some(format!("{:x}", Sha256::digest(text)).as_str()))
                })
            }) && without_empty(now) == without_empty(base)
        })
    }

    fn holds(&self, path: &str, text: &[u8]) -> bool {
        if path == ONBOARDING {
            self.ledger_holds(text)
        } else {
            self.texts(path).iter().any(|known| known == text)
        }
    }

    fn index_holds(&self, path: &str, staged: &[Entry]) -> bool {
        if staged.is_empty() {
            return !self.head.contains_key(path) || !self.theirs.contains_key(path);
        }
        let stages = self.merged.conflicts.get(path);
        staged.iter().all(|entry| {
            let known = [self.head.get(path), self.theirs.get(path)].into_iter().flatten().flatten().any(|e| e.sha == entry.sha)
                || stages.is_some_and(|stages| stages.iter().flatten().any(|(_, sha)| *sha == entry.sha));
            known || git_blob(self.root, &entry.sha).is_some_and(|blob| {
                if path == ONBOARDING {
                    self.ledger_holds(&blob)
                } else {
                    self.texts(path).iter().any(|text| hashed(self.root, path, text).as_deref() == Some(entry.sha.as_str()))
                }
            })
        })
    }
}

fn take_ledger(value: &mut Value, dir: &str) -> serde_json::Map<String, Value> {
    value
        .get_mut("managed")
        .and_then(|managed| managed.get_mut("verify_skills"))
        .and_then(Value::as_object_mut)
        .and_then(|ledger| ledger.remove(dir))
        .and_then(|files| files.as_object().cloned())
        .unwrap_or_default()
}

fn without_empty(mut value: Value) -> Value {
    if let Some(managed) = value.get_mut("managed").and_then(Value::as_object_mut)
        && managed.get("verify_skills").and_then(Value::as_object).is_some_and(serde_json::Map::is_empty)
    {
        managed.remove("verify_skills");
    }
    value
}

fn git_blob(root: &Path, sha: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("git").args(["cat-file", "blob", sha]).current_dir(root).stdin(std::process::Stdio::null()).output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn hashed(root: &Path, path: &str, text: &[u8]) -> Option<String> {
    let out = super::git::run_git_stdin(root, &["hash-object", "--stdin", &format!("--path={path}")], text);
    (out.status == Some(0)).then(|| out.stdout.unwrap_or_default().trim().to_string())
}

struct Step {
    path: String,
    now: Option<Vec<u8>>,
    before: Option<Vec<u8>>,
    executable: bool,
}

struct Plan {
    steps: Vec<Step>,
    index: Vec<(String, Option<Entry>)>,
}

fn plan(root: &Path, roots: Vec<String>, record: &Record, own_roots: &[String], cut_off: bool) -> Option<Plan> {
    let merged = merged(root, &record.branch)?;
    let mut written: BTreeSet<String> = nul_rows(root, &["diff", "--name-only", "--no-renames", "-z", "HEAD", &merged.tree])?.into_iter().collect();
    written.extend(merged.conflicts.keys().cloned());
    let pages: Vec<String> = written.iter().filter(|path| under(path, MAP_DIR)).cloned().collect();
    for page in &pages {
        written.extend(roots.iter().map(|dir| format!("{dir}{}", &page[MAP_DIR.len()..])));
    }
    if !pages.is_empty() {
        written.insert(ONBOARDING.to_string());
    }
    let mut dirty = BTreeSet::new();
    for row in nul_rows(root, &["status", "--porcelain", "--untracked-files=all", "--no-renames", "-z"])? {
        let (state, path) = (row.get(..2)?, row.get(3..)?.to_string());
        if written.contains(&path) || is_copy(&roots, &path) || path == ONBOARDING {
            dirty.insert(path);
        } else if state != "??" && (under(&path, MAP_DIR) || !own_roots.iter().any(|own| path == *own || under(&path, own.trim_end_matches('/')))) {
            return None;
        }
    }
    let mut paths = written.clone();
    paths.extend(dirty);
    let head = listing(root, &["ls-tree", "-r", "-z", "HEAD"], &paths)?;
    let theirs = listing(root, &["ls-tree", "-r", "-z", &merged.tree], &paths)?;
    let index = listing(root, &["ls-files", "-s", "-z"], &paths)?;
    let proof = Proof { root, roots: real_dirs(root), merged, head, theirs };
    let mut plan = Plan { steps: Vec::new(), index: Vec::new() };
    for path in &paths {
        let entries = [proof.head.get(path), proof.theirs.get(path), index.get(path)];
        if entries.into_iter().flatten().flatten().any(|e| !e.mode.starts_with("100")) {
            return None;
        }
        let file = root.join(path);
        let now = match std::fs::symlink_metadata(&file) {
            Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => None,
            Err(_) => return None,
            Ok(meta) if meta.is_file() => Some(std::fs::read(&file).ok()?),
            Ok(_) => return None,
        };
        let head = proof.head.get(path).and_then(|e| e.first());
        let staged = index.get(path).map(Vec::as_slice).unwrap_or_default();
        let stages_at_head = match head {
            Some(head) => staged.len() == 1 && staged[0].sha == head.sha && staged[0].mode == head.mode,
            None => staged.is_empty(),
        };
        if !stages_at_head {
            if !proof.index_holds(path, staged) {
                return None;
            }
            plan.index.push((path.clone(), head.cloned()));
        }
        if path == ONBOARDING && head.is_none() && !proof.theirs.contains_key(path) {
            continue;
        }
        let before = proof.before(path);
        if now == before || (head.is_none() && now.is_none()) {
            continue;
        }
        let proved = match now.as_deref() {
            Some(text) => proof.holds(path, text) || (cut_off && proof.git_text(path).is_some_and(|whole| whole.starts_with(text))),
            None => cut_off || !proof.theirs.contains_key(path),
        };
        if !proved {
            return None;
        }
        plan.steps.push(Step { path: path.clone(), now, before, executable: head.is_some_and(|e| e.mode == EXECUTABLE) });
    }
    Some(plan)
}

#[cfg(unix)]
fn make_executable(file: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(file)?.permissions().mode();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode | ((mode & 0o444) >> 2)))
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> std::io::Result<()> {
    Ok(())
}

fn put_back(root: &Path, git_dir: &Path, plan: &Plan) -> Result<(), String> {
    for step in &plan.steps {
        match (&step.before, &step.now) {
            (Some(before), now) => match swap_put(root, &step.path, before, now.as_deref(), &mut Vec::new()) {
                Put::Written => {}
                Put::Moved => return Err(format!("{} changed while bee put it back", step.path)),
                Put::Failed(why) => return Err(why),
            },
            (None, Some(now)) => swap_take(root, &step.path, now)?,
            (None, None) => {}
        }
        if step.executable {
            make_executable(&root.join(&step.path)).map_err(|e| format!("cannot set the mode of {}: {e}", step.path))?;
        }
    }
    match std::fs::remove_file(git_dir.join("index.lock")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("cannot remove index.lock: {e}")),
        _ => {}
    }
    map_merge::index_write(root, &plan.index)?;
    if git_dir.join("MERGE_HEAD").exists() {
        let out = run_git(root, &["merge", "--quit"]);
        if out.status != Some(0) {
            return Err(format!("git merge --quit failed: {}", out.fail_text()));
        }
    }
    Ok(())
}

fn name_kept_copies(root: &Path, since: SystemTime) {
    let kept: Vec<String> = std::fs::read_dir(root.join(".bee").join("tmp"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("map-kept-"))
        .filter(|entry| entry.metadata().and_then(|meta| meta.modified()).is_ok_and(|at| at + CLOCK_SLACK >= since))
        .map(|entry| entry.path().display().to_string())
        .collect();
    if !kept.is_empty() {
        eprintln!("warning: the killed merge had moved text that bee did not write out of the feature map; it is in {}", kept.join(", "));
    }
}

pub(crate) fn recover(root: &Path, control_root: &Path, git_dir: &Path, own_roots: &[String]) {
    let path = git_dir.join(RECORD);
    let Some(record) = read(&path) else { return };
    let Ok(since) = std::fs::metadata(&path).and_then(|meta| meta.modified()) else { return };
    let merge_head = std::fs::read_to_string(git_dir.join("MERGE_HEAD")).ok();
    if merge_head.as_deref().is_some_and(|sha| sha.trim() != record.theirs) {
        return;
    }
    if merge_head.is_some() && !std::fs::read_to_string(git_dir.join("MERGE_MSG")).is_ok_and(|message| message.lines().any(|line| line == mark(&record.token))) {
        return;
    }
    if ["SQUASH_MSG", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply"].iter().any(|name| git_dir.join(name).exists()) {
        return;
    }
    if rev(root, "HEAD").as_deref() != Some(record.head.as_str()) || rev(root, &format!("refs/heads/{}", record.branch)).as_deref() != Some(record.theirs.as_str()) {
        return;
    }
    if !owner_is_gone(control_root, record.seq) {
        return;
    }
    name_kept_copies(root, since);
    let Some(cut_off) = dead_index_lock(git_dir, since) else { return };
    if let Err(why) = complete_writes(root) {
        eprintln!("warning: the dead merge of {} is not undone: {why}", record.branch);
        return;
    }
    let Some(plan) = plan(root, copy_roots(root), &record, own_roots, cut_off) else { return };
    let traces = merge_head.is_some() || cut_off;
    if !traces && !(plan.steps.is_empty() && plan.index.is_empty()) {
        return;
    }
    if traces {
        if let Err(why) = put_back(root, git_dir, &plan) {
            eprintln!("warning: the dead merge of {} is not fully undone: {why}", record.branch);
            return;
        }
        eprintln!("worktree merge: undid the dead merge of {}, which was killed before its commit, and goes on.", record.branch);
    }
    let _ = std::fs::remove_file(path);
}
