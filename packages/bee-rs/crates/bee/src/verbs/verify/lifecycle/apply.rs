use super::super::map::{self, Body, Entry};
use super::super::plan::Pages;
use super::edit::{self, Act, Action, MapGap, Note, Offer, Page, Settled};
use super::proposal::{Decided, End, Origin, Proposal};
use super::survey::{self, Survey};
use super::symbols::{self, Follow, Sides, Text};
use crate::verbs::verdict::{git, History, PAGE_DIR};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, TryLockError};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const LOCK: &str = "feature-map";
const LOCK_WAIT: Duration = Duration::from_secs(5);
const LOCK_POLL: Duration = Duration::from_millis(50);
const ONBOARDING: &str = ".bee/onboarding.json";
pub(crate) const SKILL_NAME: &str = "verify-app";
const SKILL: &str = "---\nname: verify-app\ndescription: Verify this project by its feature map. This project has no driver yet.\ndisable-model-invocation: true\n---\n\n# Verify this project\n\nThis project has no driver. Bee fills the feature map from the approved work. `features/README.md` lists its pages.\n";
const AREAS_HEADING: &str = "Discovered areas";
const PAGES_HEADING: &str = "Pages";

pub(crate) fn skill_dir() -> &'static str {
    PAGE_DIR.rsplit_once('/').map_or(PAGE_DIR, |(dir, _)| dir)
}

pub(crate) fn skill_path() -> String {
    format!("{}/SKILL.md", skill_dir())
}

pub(crate) fn index_path() -> String {
    format!("{PAGE_DIR}/README.md")
}

pub(crate) fn page_path(name: &str) -> String {
    format!("{PAGE_DIR}/{name}.md")
}

fn index_text(survey: &Survey) -> String {
    let mut out = format!("# Features\n\nOne page for each feature of the project.\n\n## {PAGES_HEADING}\n\n## {AREAS_HEADING}\n");
    for area in &survey.areas {
        out.push('\n');
        out.push_str(&area.line());
    }
    if !survey.areas.is_empty() {
        out.push('\n');
    }
    if survey.left_out > 0 {
        out.push_str(&format!("\n{} more areas were left out.\n", survey.left_out));
    }
    out
}

const TRIES: usize = 3;

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    pub(crate) path: String,
    pub(crate) before: Option<Vec<u8>>,
}

type Wrote = BTreeMap<String, Vec<u8>>;

fn link_in(tree: &Path, rel: &str) -> Option<PathBuf> {
    let mut at = tree.to_path_buf();
    for part in Path::new(rel).components() {
        at.push(part);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink()) {
            return Some(at);
        }
    }
    None
}

enum Stop {
    Moved(String),
    Failed(String),
}

fn present(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn put(tree: &Path, rel: &str, bytes: &[u8], over: Option<&[u8]>) -> Result<(), Stop> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let target = tree.join(rel);
    let scratch = tree.join(".bee").join("tmp");
    let tmp = scratch.join(format!("map-{}-{}.tmp", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    let failed = |e: std::io::Error| Stop::Failed(format!("cannot write {rel}: {e}"));
    let ready = || -> std::io::Result<()> {
        std::fs::create_dir_all(&scratch)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        if let Ok(meta) = std::fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.sync_all()
    };
    let done = ready().map_err(failed).and_then(|()| match present(&target).map_err(failed)? {
        now if now.as_deref() == over => std::fs::rename(&tmp, &target).map_err(failed),
        _ => Err(Stop::Moved(rel.to_string())),
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

pub(crate) fn restore(tree: &Path, saved: &[Saved]) -> Vec<String> {
    let mut left = Vec::new();
    for file in saved.iter().rev() {
        let target = tree.join(&file.path);
        let back = present(&target).map_err(|e| e.to_string()).and_then(|now| match &file.before {
            _ if now == file.before => Ok(()),
            Some(bytes) => put(tree, &file.path, bytes, now.as_deref()).map_err(|stop| match stop {
                Stop::Moved(path) => format!("{path} changed while it was put back"),
                Stop::Failed(why) => why,
            }),
            None => std::fs::remove_file(&target).map_err(|e| e.to_string()),
        });
        if let Err(why) = back {
            left.push(format!("{}: {why}", file.path));
        }
    }
    left
}

fn write_one(tree: &Path, rel: &str, change: &Change, saved: &mut Vec<Saved>, wrote: &mut Wrote) -> Result<(), Stop> {
    if let Some(link) = link_in(tree, rel) {
        return Err(Stop::Failed(format!("{} is a link, and bee never writes through one", link.display())));
    }
    let full = tree.join(rel);
    match std::fs::symlink_metadata(&full) {
        Ok(meta) if !meta.is_file() => return Err(Stop::Failed(format!("{rel} is not a regular file"))),
        Ok(meta) if meta.permissions().readonly() => return Err(Stop::Failed(format!("{rel} is read-only"))),
        _ => {}
    }
    let before = present(&full).map_err(|e| Stop::Failed(format!("cannot read {rel}: {e}")))?;
    let after = change.to.as_bytes();
    if before.as_deref() == Some(after) {
        return Ok(());
    }
    if before.as_deref() != change.from.as_deref().map(str::as_bytes) {
        return Err(Stop::Moved(rel.to_string()));
    }
    put(tree, rel, after, before.as_deref())?;
    saved.push(Saved { path: rel.to_string(), before });
    wrote.insert(rel.to_string(), after.to_vec());
    Ok(())
}

fn copies(tree: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut open: Vec<String> = crate::onboard::verify_copy_dirs(tree).into_iter().map(|dir| format!("{dir}/{SKILL_NAME}")).collect();
    if let Ok(bytes) = std::fs::read(tree.join(ONBOARDING)) {
        out.insert(ONBOARDING.to_string(), bytes);
    }
    while let Some(dir) = open.pop() {
        if link_in(tree, &dir).is_some() {
            continue;
        }
        for entry in std::fs::read_dir(tree.join(&dir)).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let rel = format!("{dir}/{name}");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => open.push(rel),
                Ok(kind) if kind.is_file() => {
                    if let Ok(bytes) = std::fs::read(entry.path()) {
                        out.insert(rel, bytes);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn render(tree: &Path, saved: &mut Vec<Saved>, wrote: &mut Wrote, limits: &mut Vec<String>) -> Result<(), String> {
    let before = copies(tree);
    let rendered = crate::onboard::render_verify(tree, Some(SKILL_NAME));
    let after = copies(tree);
    for (path, bytes) in &after {
        if before.get(path) != Some(bytes) {
            saved.push(Saved { path: path.clone(), before: before.get(path).cloned() });
            wrote.insert(path.clone(), bytes.clone());
        }
    }
    limits.extend(rendered.skipped.iter().map(|row| format!("not rendered: {}", row["reason"].as_str().unwrap_or(""))));
    match rendered.failed.first() {
        None => Ok(()),
        Some(row) => Err(format!("cannot render {}: {}", row["path"].as_str().unwrap_or(""), row["error"].as_str().unwrap_or(""))),
    }
}

pub(crate) struct Tree {
    pub(crate) files: BTreeSet<String>,
    pub(crate) pages: Pages,
    pub(crate) texts: BTreeMap<String, String>,
    pub(crate) titles: BTreeMap<String, String>,
}

fn title_of(text: &str) -> Option<String> {
    text.lines().find_map(|line| line.strip_prefix("# ")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

pub(crate) fn read(root: &Path) -> Tree {
    let checkout = super::super::Checkout { root };
    let files = checkout.files(&super::super::Tree::Worktree);
    let mut texts = BTreeMap::new();
    let mut pages = Pages::new();
    for path in checkout.page_paths(&super::super::Tree::Worktree, &files) {
        let Some(name) = path.strip_prefix(PAGE_DIR).and_then(|p| p.strip_prefix('/')).and_then(|p| p.strip_suffix(".md")) else { continue };
        if name.contains('/') || name == "README" {
            continue;
        }
        let Some(text) = checkout.read(&super::super::Tree::Worktree, &path) else { continue };
        pages.insert(name.to_string(), map::parse(&text));
        texts.insert(name.to_string(), text);
    }
    let titles = texts.iter().filter_map(|(name, text)| Some((name.clone(), title_of(text)?))).collect();
    pages.extend(checkout.oversized(&files));
    Tree { files, pages, texts, titles }
}

#[derive(Clone)]
pub(crate) struct Part {
    pub(crate) origin: Origin,
    pub(crate) page: String,
    pub(crate) title: String,
    pub(crate) proposal: Proposal,
}

pub(crate) struct Change {
    from: Option<String>,
    to: String,
}

#[derive(Default)]
struct Again {
    parts: Vec<Part>,
    covered: BTreeSet<String>,
    moved: BTreeMap<String, String>,
    refused: BTreeMap<String, String>,
    skill: bool,
    index: bool,
    follow: bool,
}

#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) actions: Vec<Action>,
    pub(crate) gaps: Vec<MapGap>,
    pub(crate) changes: BTreeMap<String, Change>,
    again: Again,
}

impl Plan {
    fn change(&mut self, path: String, from: Option<String>, to: String) {
        match self.changes.get_mut(&path) {
            Some(change) => change.to = to,
            None => {
                self.changes.insert(path, Change { from, to });
            }
        }
    }

    fn asks(&self) -> Vec<(Act, &str, Option<&str>, &[String])> {
        self.actions.iter().map(|a| (a.action, a.feature.as_str(), a.behavior.as_deref(), a.fields.as_slice())).collect()
    }
}

impl Plan {
    #[allow(dead_code)]
    pub(crate) fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.changes.iter().filter_map(|(path, change)| Some((path.strip_prefix(PAGE_DIR)?.strip_prefix('/')?.strip_suffix(".md")?, change.to.as_str()))).filter(|(name, _)| *name != "README")
    }
}

pub(crate) struct Scope<'a> {
    pub(crate) parts: &'a [Part],
    pub(crate) covered: &'a BTreeSet<String>,
    pub(crate) outward: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) skill: bool,
    pub(crate) index: bool,
    pub(crate) moved: &'a BTreeMap<String, String>,
    pub(crate) follow: bool,
}

fn linked(index: &str, name: &str) -> bool {
    [format!("({name}.md"), format!("(./{name}.md"), format!("`{name}.md`")].iter().any(|form| index.contains(form))
}

fn moved_paths(block: &mut Value, moved: &BTreeMap<String, String>) -> bool {
    let mut changed = false;
    let mut swap = |list: Option<&mut Value>| {
        for item in list.and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(new) = item.as_str().and_then(|old| moved.get(old)) {
                *item = json!(new);
                changed = true;
            }
        }
    };
    swap(block.get_mut("paths"));
    swap(block.get_mut("depends_on"));
    for behavior in block.get_mut("behaviors").and_then(Value::as_array_mut).into_iter().flatten() {
        swap(behavior.get_mut("paths"));
    }
    changed
}

fn listed(root: &Path, args: &[&str]) -> Vec<String> {
    let out = git(root, History::AsShown, args).unwrap_or_default();
    out.split(|b| *b == 0).filter(|p| !p.is_empty()).map(|p| String::from_utf8_lossy(p).into_owned()).collect()
}

fn commit_of(root: &Path, args: &[&str]) -> Option<String> {
    git(root, History::AsShown, args).map(|out| String::from_utf8_lossy(&out).trim().to_string()).filter(|sha| !sha.is_empty())
}

pub(crate) fn committed(root: &Path, rev: &str, file: &str) -> Text {
    match git(root, History::AsShown, &["cat-file", "blob", &format!("{rev}:./{file}")]) {
        None => Text::Gone,
        Some(bytes) if bytes.len() as u64 > symbols::SOURCE_LIMIT => Text::Unread("the file is above 1 MiB"),
        Some(bytes) => String::from_utf8(bytes).map_or(Text::Unread("the file cannot be read as text"), Text::Read),
    }
}

struct Since {
    changed: BTreeSet<String>,
    renames: BTreeMap<String, String>,
}

fn since(root: &Path, rev: &str) -> Since {
    let mut changed: BTreeSet<String> = listed(root, &["diff", "--name-only", "--no-renames", "--relative", "-z", rev, "--"]).into_iter().collect();
    changed.extend(listed(root, &["ls-files", "-z", "--others", "--exclude-standard"]));
    let fields = listed(root, &["diff", "-M", "-l0", "--name-status", "--diff-filter=R", "--relative", "-z", rev, "--"]);
    let renames = fields.as_chunks::<3>().0.iter().map(|[_, old, new]| (old.clone(), new.clone())).collect();
    Since { changed, renames }
}

fn page_commits(root: &Path, page: &str) -> Option<(String, String)> {
    let head = commit_of(root, &["rev-parse", "--verify", "-q", "HEAD"])?;
    let written = commit_of(root, &["log", "-n", "1", "--format=%H", "--", page]);
    Some((written.unwrap_or_else(|| head.clone()), head))
}

fn follow_one(root: &Path, commits: Option<&(String, String)>, entry: &Entry, seen: &mut BTreeMap<String, Since>) -> Follow {
    if !symbols::within(root, &entry.file) {
        return Follow::Lost(symbols::Unclear { why: "the path leads outside the project".to_string(), candidates: Vec::new() });
    }
    let Some((first, head)) = commits.cloned() else { return Follow::Holds };
    let gone = std::fs::symlink_metadata(root.join(&entry.file)).is_err();
    if !gone && !seen.entry(first.clone()).or_insert_with(|| since(root, &first)).changed.contains(&entry.file) {
        return Follow::Holds;
    }
    let now = |file: &str| symbols::read_within(root, file);
    let stands = match (&entry.symbol, now(&entry.file)) {
        (_, Text::Outside) => false,
        (None, text) => !matches!(text, Text::Gone),
        (Some(symbol), text) => symbols::one(&entry.file, &text, symbol).is_ok(),
    };
    if stands {
        return Follow::Holds;
    }
    let touched = commit_of(root, &["log", "-n", "1", "--format=%H", "HEAD", "--", &entry.file]).and_then(|sha| commit_of(root, &["rev-parse", "--verify", "-q", &format!("{sha}^")]));
    let mut lost = Follow::Holds;
    for rev in [Some(first), Some(head), touched].into_iter().flatten() {
        let found = seen.entry(rev.clone()).or_insert_with(|| since(root, &rev));
        let before = |file: &str| committed(root, &rev, file);
        let sides = Sides { before: &before, now: &now, renames: &found.renames, changed: &found.changed };
        match symbols::follow(&entry.file, entry.symbol.as_deref(), &sides) {
            Follow::Holds => {}
            moved @ Follow::Moved { .. } => return moved,
            why @ Follow::Lost(_) => lost = why,
        }
    }
    lost
}

fn follow_entries(root: &Path, tree: &Tree, texts: &mut BTreeMap<String, String>, out: &mut Plan) {
    let mut seen = BTreeMap::new();
    for (name, text) in texts.clone() {
        let Body::Block(parsed) = map::parse(&text).body else { continue };
        if parsed.behaviors.iter().all(|b| map::entry_points(b).is_empty()) {
            continue;
        }
        let Some(span) = map::fence_spans(&text).ok().and_then(|s| s.into_iter().next()) else { continue };
        let Ok(mut block) = serde_json::from_str::<Value>(&text[span]) else { continue };
        let commits = page_commits(root, &page_path(&name));
        let mut actions = Vec::new();
        for (at, behavior) in parsed.behaviors.iter().enumerate() {
            let mut kept: Vec<Entry> = Vec::new();
            let mut moved: Vec<(Entry, Entry)> = Vec::new();
            for entry in map::entry_points(behavior) {
                let next = match follow_one(root, commits.as_ref(), entry, &mut seen) {
                    Follow::Holds => entry.clone(),
                    Follow::Moved { file, symbol } => {
                        let next = Entry { file, symbol };
                        moved.push((entry.clone(), next.clone()));
                        next
                    }
                    Follow::Lost(unclear) => {
                        let detail = format!("entry_unresolved: {}: {}", entry.label(), unclear.detail());
                        out.gaps.push(MapGap { feature: name.clone(), behavior: Some(behavior.id.clone()), detail, note: Note::Plain });
                        entry.clone()
                    }
                };
                if !kept.iter().any(|have| have.same(&next)) {
                    kept.push(next);
                }
            }
            if moved.is_empty() {
                continue;
            }
            block["behaviors"][at]["entry_points"] = json!(kept);
            let mut action = Action::new(Act::Update, &name, Some(&behavior.id), "the entry point moved, and the proof names the new place");
            action.fields = vec!["entry_points".to_string()];
            action.from = json!(moved.iter().map(|(old, _)| old).collect::<Vec<_>>());
            action.to = json!(moved.iter().map(|(_, new)| new).collect::<Vec<_>>());
            actions.push(action);
        }
        if actions.is_empty() {
            continue;
        }
        let Some(new) = edit::with_block(&text, &block) else { continue };
        if let Some(blocked) = too_large(&name, &new) {
            out.actions.push(blocked);
            continue;
        }
        out.actions.extend(actions);
        texts.insert(name.clone(), new.clone());
        out.change(page_path(&name), tree.texts.get(&name).cloned(), new);
    }
}

fn too_large(name: &str, text: &str) -> Option<Action> {
    let why = super::super::over_read_limit(text.len() as u64)?;
    Some(Action::new(Act::Blocked, name, None, format!("the page would be {why}, so it is not written")))
}

pub(crate) fn plan(root: &Path, tree: &Tree, scope: &Scope) -> Plan {
    let again = Again { parts: scope.parts.to_vec(), covered: scope.covered.clone(), moved: scope.moved.clone(), refused: BTreeMap::new(), skill: scope.skill, index: scope.index, follow: scope.follow };
    let mut out = Plan { again, ..Plan::default() };
    let refused = RefCell::new(BTreeMap::new());
    let outward = |command: &str| {
        let what = (scope.outward)(command);
        if let Some(what) = &what {
            refused.borrow_mut().insert(command.to_string(), what.clone());
        }
        what
    };
    let mut texts = tree.texts.clone();
    let mut groups: Vec<(String, &Part, bool, Vec<&Decided>)> = Vec::new();
    for part in scope.parts {
        let mut retired: BTreeMap<String, Vec<&Decided>> = BTreeMap::new();
        if matches!(part.origin, Origin::Cell(_)) {
            for decided in part.proposal.decided.iter().filter(|d| d.change == End::Retire) {
                retired.entry(decided.behavior.feature.to_string()).or_default().push(decided);
            }
        }
        let own = retired.remove(&part.page).unwrap_or_default();
        groups.push((part.page.clone(), part, true, own));
        groups.extend(retired.into_iter().map(|(page, list)| (page, part, false, list)));
    }
    let settle = |entry: &Entry| match &entry.symbol {
        None if symbols::within(root, &entry.file) => Settled::Bare,
        None => Settled::Outside,
        Some(symbol) => match symbols::read_within(root, &entry.file) {
            Text::Outside => Settled::Outside,
            text => symbols::one(&entry.file, &text, symbol).map_or_else(Settled::Unclear, Settled::Named),
        },
    };
    let empty = Proposal::default();
    for (name, part, offered, retire) in groups {
        let path = page_path(&name);
        let text = texts.get(&name).cloned();
        let there = std::fs::symlink_metadata(root.join(&path)).is_ok();
        if (text.is_none() && there) || link_in(root, &path).is_some() {
            let why = match tree.pages.get(&name).map(|page| &page.body) {
                Some(Body::Invalid(why)) => format!("the page cannot be read, so it is not touched: {why}"),
                _ => "the page cannot be read, so it is not touched".to_string(),
            };
            out.actions.push(Action::new(Act::Blocked, &name, None, why));
            continue;
        }
        if text.is_none() && !offered {
            out.actions.push(Action::new(Act::Blocked, &name, None, "decided names a page that is not there"));
            continue;
        }
        let offer = Offer { proposal: if offered { &part.proposal } else { &empty }, retire, origin: &part.origin, covered: scope.covered, title: &part.title, outward: &outward, settle: &settle };
        let merged = edit::merge(&Page { name: &name, text: text.as_deref() }, &offer);
        let new = merged.text.filter(|new| texts.get(&name) != Some(new));
        if let Some(blocked) = new.as_deref().and_then(|new| too_large(&name, new)) {
            out.actions.push(blocked);
            continue;
        }
        out.actions.extend(merged.actions);
        out.gaps.extend(merged.gaps);
        if let Some(new) = new {
            texts.insert(name.clone(), new.clone());
            out.change(path, tree.texts.get(&name).cloned(), new);
        }
    }
    if !scope.moved.is_empty() {
        for (name, text) in texts.clone() {
            let Some(span) = map::fence_spans(&text).ok().and_then(|s| s.into_iter().next()) else { continue };
            let Ok(mut block) = serde_json::from_str::<Value>(&text[span]) else { continue };
            if !matches!(map::parse(&text).body, Body::Block(_)) || !moved_paths(&mut block, scope.moved) {
                continue;
            }
            if let Some(new) = edit::with_block(&text, &block) {
                if let Some(blocked) = too_large(&name, &new) {
                    out.actions.push(blocked);
                    continue;
                }
                let mut action = Action::new(Act::Update, &name, None, "git renamed a file of the page");
                action.fields = vec!["paths".to_string()];
                action.to = json!(scope.moved);
                out.actions.push(action);
                texts.insert(name.clone(), new.clone());
                out.change(page_path(&name), tree.texts.get(&name).cloned(), new);
            }
        }
    }
    if scope.follow {
        follow_entries(root, tree, &mut texts, &mut out);
    }
    let skill = skill_path();
    if scope.skill && std::fs::symlink_metadata(root.join(&skill)).is_err() {
        out.actions.push(Action::new(Act::Create, SKILL_NAME, None, format!("{skill} is missing")));
        out.change(skill, None, SKILL.to_string());
    }
    if scope.index {
        let path = index_path();
        let present = std::fs::read_to_string(root.join(&path)).ok();
        let there = std::fs::symlink_metadata(root.join(&path)).is_ok();
        if present.is_none() && there {
            out.actions.push(Action::new(Act::Blocked, SKILL_NAME, None, format!("{path} cannot be read, so it is not touched")));
            out.again.refused = refused.into_inner();
            return out;
        }
        if present.is_none() {
            out.actions.push(Action::new(Act::Create, SKILL_NAME, None, format!("{path} is missing")));
        }
        let mut index = present.clone().unwrap_or_else(|| index_text(&survey::survey(root, &tree.files)));
        for (name, text) in &texts {
            if linked(&index, name) {
                continue;
            }
            let title = title_of(text).unwrap_or_else(|| name.clone()).replace(['[', ']'], " ");
            index = edit::add_item(&index, PAGES_HEADING, &format!("- [{title}]({name}.md)"));
            out.actions.push(Action::new(Act::Update, name, None, "the index does not link the page"));
        }
        if present.as_ref() != Some(&index) {
            out.change(path, present, index);
        }
    }
    out.again.refused = refused.into_inner();
    out
}

#[derive(Default)]
pub(crate) struct Written {
    pub(crate) saved: Vec<Saved>,
    pub(crate) failed: Option<String>,
    pub(crate) limits: Vec<String>,
}

pub(crate) struct MapLock {
    _file: File,
}

pub(crate) fn hold(root: &Path) -> Result<MapLock, String> {
    let dir = crate::lock::locks_dir(root);
    let path = dir.join(LOCK);
    let failed = |e: std::io::Error| format!("cannot lock {}: {e}", path.display());
    std::fs::create_dir_all(&dir).map_err(failed)?;
    let file = File::options().write(true).create(true).truncate(false).open(&path).map_err(failed)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(MapLock { _file: file }),
            Err(TryLockError::WouldBlock) if start.elapsed() < LOCK_WAIT => std::thread::sleep(LOCK_POLL),
            Err(TryLockError::WouldBlock) => return Err(format!("lock \"{LOCK}\" busy: another process still holds it after {} seconds", LOCK_WAIT.as_secs())),
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

pub(crate) fn linked_tree(root: &Path) -> bool {
    git(root, History::AsShown, &["rev-parse", "--absolute-git-dir"]).is_some_and(|dir| Path::new(String::from_utf8_lossy(&dir).trim()).parent().and_then(Path::file_name).is_some_and(|name| name == "worktrees"))
}

fn attempt(root: &Path, plan: &Plan, out: &mut Written, wrote: &mut Wrote) -> Result<(), Stop> {
    let order = |path: &String| (*path == index_path(), path.clone());
    let mut paths: Vec<&String> = plan.changes.keys().collect();
    paths.sort_by_key(|p| order(p));
    paths.into_iter().try_for_each(|path| write_one(root, path, &plan.changes[path], &mut out.saved, wrote))?;
    if linked_tree(root) || !root.join(skill_path()).is_file() {
        return Ok(());
    }
    render(root, &mut out.saved, wrote, &mut out.limits).map_err(Stop::Failed)
}

fn merged_again(root: &Path, plan: &Plan) -> Plan {
    let again = &plan.again;
    let refused = |command: &str| again.refused.get(command).cloned();
    let scope = Scope { parts: &again.parts, covered: &again.covered, outward: &refused, skill: again.skill, index: again.index, moved: &again.moved, follow: again.follow };
    let mut fresh = self::plan(root, &read(root), &scope);
    fresh.changes.retain(|path, _| plan.changes.contains_key(path));
    fresh
}

fn undo(root: &Path, saved: Vec<Saved>, wrote: &Wrote) -> Vec<String> {
    let (ours, theirs): (Vec<Saved>, Vec<Saved>) = saved.into_iter().partition(|file| present(&root.join(&file.path)).is_ok_and(|now| now.as_ref() == wrote.get(&file.path) || now == file.before));
    let mut left = restore(root, &ours);
    left.extend(theirs.iter().map(|file| format!("{}: it changed after bee wrote it", file.path)));
    left
}

pub(crate) fn write(root: &Path, plan: &Plan) -> Written {
    let mut fresh: Option<Plan> = None;
    let mut tries = 1;
    loop {
        let mut out = Written::default();
        let mut wrote = Wrote::new();
        let (why, moved) = match attempt(root, fresh.as_ref().unwrap_or(plan), &mut out, &mut wrote) {
            Ok(()) => return out,
            Err(Stop::Failed(why)) => (why, false),
            Err(Stop::Moved(path)) => (format!("{path} changed during the write, so nothing is written; run it again"), true),
        };
        let left = undo(root, std::mem::take(&mut out.saved), &wrote);
        if moved && left.is_empty() && tries < TRIES {
            let next = merged_again(root, plan);
            if next.asks() == plan.asks() {
                fresh = Some(next);
                tries += 1;
                continue;
            }
        }
        out.failed = Some(if left.is_empty() { why } else { format!("{why}; not put back: {}", left.join(", ")) });
        return out;
    }
}

pub(crate) fn moved(root: &Path, tree: &Tree) -> BTreeMap<String, String> {
    let lost: BTreeSet<String> = tree
        .pages
        .values()
        .filter_map(|page| match &page.body {
            Body::Block(block) => Some(block),
            Body::NoData | Body::Invalid(_) => None,
        })
        .flat_map(|block| block.paths.iter().chain(&block.depends_on).chain(block.behaviors.iter().flat_map(|b| &b.paths)))
        .filter(|p| !p.text.contains('*') && !tree.files.contains(&p.text))
        .map(|p| p.text.clone())
        .collect();
    let mut out = BTreeMap::new();
    if lost.is_empty() {
        return out;
    }
    let read = |args: &[&str]| git(root, History::AsShown, args).map(|o| String::from_utf8_lossy(&o).into_owned()).unwrap_or_default();
    let renames = |text: String| -> Vec<(String, String)> {
        text.lines()
            .filter_map(|line| {
                let mut parts = line.split('\t');
                parts.next().filter(|status| status.starts_with('R'))?;
                Some((parts.next()?.to_string(), parts.next()?.to_string()))
            })
            .collect()
    };
    let mut steps = renames(read(&["log", "-M", "--diff-filter=R", "--name-status", "--format=", "--relative", "-n", "200"]));
    steps.reverse();
    steps.extend(renames(read(&["diff", "-M", "--name-status", "--diff-filter=R", "--relative", "HEAD", "--"])));
    for old in lost {
        let mut at = old.clone();
        for (from, to) in &steps {
            if *from == at {
                at = to.clone();
            }
        }
        if at != old && tree.files.contains(&at) {
            out.insert(old, at);
        }
    }
    out
}
