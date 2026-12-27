mod config;
mod cost;
mod decided;
mod judge;
mod lifecycle;
mod map;
mod packages;
mod plan;
mod record;
mod reference;
mod run;
mod snapshot;
mod toml;
mod tree;
mod trust;
mod upkeep;

pub(crate) use config::{Budget, Stage};
#[allow(unused_imports)]
pub(crate) use map::Entry;
#[allow(unused_imports)]
pub(crate) use lifecycle::{NOTE_ONLY, apply_for_cell, closing, decided_for, draft_for, few_checks_now, map_action, merge_pages, open_requests, overview, owed, repair_command, PROVE_EACH, STARTED, preview, Preview, parse_proposal, restore, undo, seed_for, write_mode, Action, Applied, Draft, Overview, Saved, Seed, WriteMode};
pub(crate) use lifecycle::{complete_writes, swap_present, swap_put, swap_take, swap_unopened, Put};
pub(crate) use plan::{Gap, GapKind, Item, NO_CHECK};
pub(crate) use record::{commit_outcomes, conclusion_of, duty_identity, self_approved, Outcome, Seen};

use self::cost::Project;
use self::tree::{Listing, Located};
use self::lifecycle::symbols;
pub(crate) use self::map::{Body, Risk};
use self::map::Start;
use self::plan::{Input, Pages, Side};
use crate::config_layers::{self, CorruptPolicy, Layer};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::test_impact;
use crate::verbs::test_runner;
use crate::verbs::verdict::{self, git, History, PAGE_DIR};
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::rc::Rc;
use std::time::Instant;

pub(crate) const SCHEMA: &str = "bee-verify/1";
pub(crate) const OWNER_ANSWER: &str = "only the owner can confirm a changed expectation, and bee has no channel for that now: a row of `bee decisions log` is a note and no approval, so it closes no gap";
pub(crate) const OPEN_END: &str = "you may repair the code, add a missing check or take a weaker map back; only the owner can confirm a changed expectation; you may end with unverified and the list of what is missing";
const EXIT_USAGE: u8 = 2;
const EXIT_REGRESSION: u8 = 1;
const EXIT_CHANGES_NEEDED: u8 = 3;
const READ_LIMIT: u64 = 1024 * 1024;
const CONFIG: &str = ".bee/config.json";
const LINK_HOPS: usize = 40;
const LIMITS: [&str; 5] = [
    "Bee and the worker are one system user. A worker can write past each record.",
    "The cost scan knows the signs of a list. A program that starts a stack in compiled code is seen only while it runs, and only on Linux. A process that leaves the group of the check under another name is not seen and can stay.",
    "The package graph knows JavaScript and Rust manifests.",
    "A project that ignores `.bee/verify/` in git has no map at the base, so bee cannot see that its map got weaker.",
    "The snapshot does not hold ignored build output. A check on a built program must build it or name `build`; `--fresh` runs it again.",
];

pub(crate) struct Request {
    pub(crate) stage: Stage,
    pub(crate) base: Option<String>,
    pub(crate) files: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Conclusion {
    LocalPass,
    LocalFail,
    LocalIncomplete,
    Verified,
    Unverified,
    Rejected,
    Clean,
    Regression,
    ChangesNeeded,
}

impl Conclusion {
    fn exit(self) -> u8 {
        match self {
            Conclusion::LocalPass | Conclusion::Verified | Conclusion::Clean => 0,
            Conclusion::LocalFail | Conclusion::Rejected | Conclusion::Regression => EXIT_REGRESSION,
            Conclusion::LocalIncomplete | Conclusion::Unverified | Conclusion::ChangesNeeded => EXIT_CHANGES_NEEDED,
        }
    }

    pub(crate) fn word(self) -> &'static str {
        match self {
            Conclusion::LocalPass => "local_pass",
            Conclusion::LocalFail => "local_fail",
            Conclusion::LocalIncomplete => "local_incomplete",
            Conclusion::Verified => "verified",
            Conclusion::Unverified => "unverified",
            Conclusion::Rejected => "rejected",
            Conclusion::Clean => "clean",
            Conclusion::Regression => "regression",
            Conclusion::ChangesNeeded => "changes_needed",
        }
    }

    fn lower(self, verification: &str) -> Conclusion {
        match (self, verification) {
            (Conclusion::Rejected, _) | (_, "rejected") => Conclusion::Rejected,
            (Conclusion::Verified, "verified") => Conclusion::Verified,
            _ => Conclusion::Unverified,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MapState {
    Ok,
    Gaps,
    Missing,
}

#[derive(Debug, Serialize)]
pub(crate) struct MapReport {
    pub(crate) state: MapState,
    pub(crate) gaps: Vec<Gap>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TestState {
    NotNeeded,
    Green,
    Red,
    Missing(plan::Gone),
}

impl Serialize for TestState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            TestState::NotNeeded => "not_needed",
            TestState::Green => "green",
            TestState::Red => "red",
            TestState::Missing(why) => why.word(),
        })
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct Tests {
    pub(crate) selection: &'static str,
    pub(crate) commands: Vec<String>,
    pub(crate) reason: Option<String>,
    pub(crate) requested: bool,
    pub(crate) state: Option<TestState>,
    pub(crate) reused_from: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct CostReport {
    pub(crate) planned_secs: u64,
    pub(crate) actual_ms: Option<u64>,
    pub(crate) environments: BTreeMap<Start, u64>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Report {
    pub(crate) schema: &'static str,
    pub(crate) stage: &'static str,
    #[serde(skip)]
    pub(crate) kind: Stage,
    pub(crate) run_id: Option<String>,
    pub(crate) project: String,
    pub(crate) base: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) trusted_base: Vec<String>,
    #[serde(skip)]
    pub(crate) default_bases: BTreeSet<String>,
    pub(crate) commit: Option<String>,
    pub(crate) snapshot: Option<String>,
    pub(crate) files: Vec<String>,
    pub(crate) map: MapReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) references: Option<reference::Asked>,
    pub(crate) planned: Vec<Item>,
    pub(crate) deferred: Vec<Item>,
    pub(crate) tests: Option<Tests>,
    pub(crate) missing: Vec<Item>,
    pub(crate) cost: CostReport,
    pub(crate) conclusion: Option<Conclusion>,
    pub(crate) reasons: Vec<String>,
    pub(crate) map_approval: (),
    pub(crate) next: Vec<String>,
    #[serde(skip)]
    pub(crate) few_checks: Vec<String>,
    #[serde(skip)]
    pub(crate) unread: Vec<String>,
    pub(crate) resources: Option<Value>,
    pub(crate) limits: &'static [&'static str],
    pub(crate) policy: Budget,
    pub(crate) bee_version: &'static str,
}

#[derive(Clone)]
enum Tree {
    Worktree,
    Commit(String),
}

enum Followed {
    At(String),
    Loop,
}

struct Checkout<'a> {
    root: &'a Path,
    unread: RefCell<BTreeSet<String>>,
    doubts: RefCell<BTreeSet<String>>,
    listed: RefCell<BTreeMap<String, Option<Rc<Listing>>>>,
    place: OnceCell<(String, Option<String>)>,
}

impl Tree {
    fn whence(&self) -> String {
        match self {
            Tree::Worktree => "in the work tree".to_string(),
            Tree::Commit(rev) => format!("at {rev}"),
        }
    }
}

pub(crate) fn absent_at(root: &Path, rev: &str, path: &str) -> bool {
    Checkout::new(root).absent(rev, path)
}

impl<'a> Checkout<'a> {
    fn new(root: &'a Path) -> Checkout<'a> {
        Checkout { root, unread: RefCell::default(), doubts: RefCell::default(), listed: RefCell::default(), place: OnceCell::new() }
    }

    fn unread(&self) -> Vec<String> {
        self.unread.borrow().iter().cloned().collect()
    }

    fn unread_count(&self) -> usize {
        self.unread.borrow().len()
    }

    fn cannot_read(&self, what: String) {
        self.unread.borrow_mut().insert(what);
    }

    fn in_tree(&self, path: &str) -> Option<String> {
        let prefix = self.prefix();
        let mut parts: Vec<&str> = Vec::new();
        if path.starts_with('/') {
            return None;
        }
        for part in prefix.split('/').chain(path.split('/')) {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop()?;
                }
                name => parts.push(name),
            }
        }
        Some(parts.join("/"))
    }

    fn listing(&self, rev: &str) -> Option<Rc<Listing>> {
        self.listed.borrow_mut().entry(rev.to_string()).or_insert_with(|| Listing::of(self.root, rev).map(Rc::new)).clone()
    }

    fn absent(&self, rev: &str, path: &str) -> bool {
        let Some(full) = self.in_tree(path) else { return true };
        self.listing(rev).is_some_and(|listing| matches!(listing.locate(&full), Located::Absent))
    }

    fn lost(&self, rev: &str, path: &str) {
        self.cannot_read(format!("git cannot read {path} at {rev}"));
    }

    fn unclear(&self, tree: &Tree, path: &str, why: &str) {
        self.cannot_read(format!("{path} {} {why}", tree.whence()));
    }

    fn committed(&self, rev: &str, path: &str) -> symbols::Text {
        match self.bytes(&Tree::Commit(rev.to_string()), path) {
            Some(bytes) if bytes.len() as u64 > symbols::SOURCE_LIMIT => symbols::Text::Unread("the file is above 1 MiB"),
            Some(bytes) => String::from_utf8(bytes).map_or(symbols::Text::Unread("the file cannot be read as text"), symbols::Text::Read),
            None if self.absent(rev, path) => symbols::Text::Gone,
            None => symbols::Text::Unread("git cannot read the file"),
        }
    }

    fn git_text(&self, args: &[&str]) -> Option<String> {
        git(self.root, History::AsShown, args).map(|out| String::from_utf8_lossy(&out).trim().to_string())
    }

    fn commit(&self, rev: &str) -> Option<String> {
        self.git_text(&["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")])
    }

    fn files(&self, tree: &Tree) -> BTreeSet<String> {
        let prefix = self.prefix();
        match tree {
            Tree::Worktree => {
                let out = git(self.root, History::AsShown, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).unwrap_or_else(|| {
                    self.cannot_read("git cannot list the files of the work tree".to_string());
                    Vec::new()
                });
                out.split(|b| *b == 0)
                    .filter(|p| !p.is_empty())
                    .map(|p| String::from_utf8_lossy(p).into_owned())
                    .filter(|p| self.root.join(p).symlink_metadata().is_ok())
                    .collect()
            }
            Tree::Commit(rev) => {
                let Some(listing) = self.listing(rev) else {
                    self.cannot_read(format!("git cannot list the files at {rev}"));
                    return BTreeSet::new();
                };
                listing.paths().filter_map(|path| path.strip_prefix(prefix.as_str())).map(str::to_string).collect()
            }
        }
    }

    fn text_of(&self, tree: &Tree, path: &str, bytes: Vec<u8>) -> Option<String> {
        String::from_utf8(bytes).map_err(|_| self.unclear(tree, path, "is not UTF-8 text")).ok()
    }

    fn read(&self, tree: &Tree, path: &str) -> Option<String> {
        self.text_of(tree, path, self.bytes(tree, path)?)
    }

    fn script(&self, tree: &Tree, path: &str) -> Option<String> {
        let bytes = match tree {
            Tree::Worktree => self.found(tree, path, false)?,
            Tree::Commit(rev) => match self.followed(rev, path)? {
                Followed::At(full) => self.at_commit(tree, rev, path, &full, false)?,
                Followed::Loop => {
                    self.unclear(tree, path, "is a loop of links");
                    return None;
                }
            },
        };
        match String::from_utf8(bytes) {
            Ok(text) => Some(text),
            Err(e) if e.as_bytes().contains(&0) => None,
            Err(e) => Some(String::from_utf8_lossy(e.as_bytes()).into_owned()),
        }
    }

    fn followed(&self, rev: &str, path: &str) -> Option<Followed> {
        if path.starts_with('/') {
            return None;
        }
        let prefix = self.prefix();
        let Some(listing) = self.listing(rev) else {
            self.lost(rev, path);
            return None;
        };
        let mut rest: VecDeque<String> = prefix.split('/').chain(path.split('/')).map(str::to_string).collect();
        let mut at: Vec<String> = Vec::new();
        let mut hops = 0;
        while let Some(part) = rest.pop_front() {
            match part.as_str() {
                "" | "." => {}
                ".." => {
                    at.pop()?;
                }
                _ => {
                    at.push(part);
                    let Some(oid) = listing.link(&at.join("/")) else { continue };
                    if hops == LINK_HOPS {
                        return Some(Followed::Loop);
                    }
                    hops += 1;
                    let Some(target) = git(self.root, History::AsCommitted, &["cat-file", "blob", oid]) else {
                        self.lost(rev, path);
                        return None;
                    };
                    let target = String::from_utf8_lossy(&target);
                    if target.starts_with('/') {
                        return None;
                    }
                    at.pop();
                    target.split('/').rev().for_each(|part| rest.push_front(part.to_string()));
                }
            }
        }
        Some(Followed::At(at.join("/")))
    }

    fn bytes(&self, tree: &Tree, path: &str) -> Option<Vec<u8>> {
        self.found(tree, path, true)
    }

    fn found(&self, tree: &Tree, path: &str, named: bool) -> Option<Vec<u8>> {
        match tree {
            Tree::Worktree => {
                let full = self.root.join(path);
                let meta = match std::fs::metadata(&full) {
                    Ok(meta) => meta,
                    Err(e) => {
                        if !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) {
                            self.unclear(tree, path, "cannot be read");
                        }
                        return None;
                    }
                };
                if !meta.is_file() {
                    if named {
                        self.unclear(tree, path, "is a folder, no file");
                    }
                    return None;
                }
                if over_read_limit(meta.len()).is_some() {
                    return None;
                }
                std::fs::read(full).map_err(|_| self.unclear(tree, path, "cannot be read")).ok()
            }
            Tree::Commit(rev) => self.at_commit(tree, rev, path, &self.in_tree(path)?, named),
        }
    }

    fn at_commit(&self, tree: &Tree, rev: &str, path: &str, full: &str, named: bool) -> Option<Vec<u8>> {
        let Some(listing) = self.listing(rev) else {
            self.lost(rev, path);
            return None;
        };
        match listing.locate(full) {
            Located::Absent => None,
            Located::Files(oids) if oids.len() == 1 => {
                let found = git(self.root, History::AsCommitted, &["cat-file", "blob", oids[0]]);
                if found.is_none() {
                    self.lost(rev, path);
                }
                found
            }
            Located::Files(_) => {
                self.unclear(tree, path, "stands for two names that are no text");
                None
            }
            Located::Folder | Located::Module if !named => None,
            Located::Folder => {
                self.unclear(tree, path, "is a folder, no file");
                None
            }
            Located::Module => {
                self.unclear(tree, path, "is in a submodule");
                None
            }
            Located::Unclear(why) => {
                self.unclear(tree, path, why);
                None
            }
        }
    }

    fn texts(&self, tree: &Tree, paths: Vec<String>) -> Vec<(String, String)> {
        let Tree::Commit(rev) = tree else {
            return paths.into_iter().filter_map(|path| self.read(tree, &path).map(|text| (path, text))).collect();
        };
        let Some(listing) = self.listing(rev) else {
            paths.iter().for_each(|path| self.lost(rev, path));
            return Vec::new();
        };
        let mut asked: Vec<(String, String)> = Vec::new();
        for path in paths {
            let Some(full) = self.in_tree(&path) else { continue };
            match listing.locate(&full) {
                Located::Absent => {}
                Located::Files(oids) => asked.extend(oids.into_iter().map(|oid| (path.clone(), oid.to_string()))),
                Located::Folder => self.unclear(tree, &path, "is a folder, no file"),
                Located::Module => self.unclear(tree, &path, "is in a submodule"),
                Located::Unclear(why) => self.unclear(tree, &path, why),
            }
        }
        self.blobs(rev, asked).into_iter().filter_map(|(path, bytes)| Some((path.clone(), self.text_of(tree, &path, bytes)?))).collect()
    }

    fn blobs(&self, rev: &str, asked: Vec<(String, String)>) -> Vec<(String, Vec<u8>)> {
        if asked.is_empty() {
            return Vec::new();
        }
        let lines: String = asked.iter().map(|(_, oid)| format!("{oid}\n")).collect();
        let out = crate::verbs::worktree::git_in(self.root).args(["--no-replace-objects", "cat-file", "--batch"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok().and_then(|mut child| {
            let mut stdin = child.stdin.take()?;
            let writer = std::thread::spawn(move || stdin.write_all(lines.as_bytes()));
            let out = child.wait_with_output().ok()?;
            writer.join().ok()?.ok()?;
            out.status.success().then_some(out.stdout)
        });
        let out = out.unwrap_or_default();
        let mut rest = out.as_slice();
        asked
            .into_iter()
            .filter_map(|(path, _)| {
                let found = next_blob(&mut rest);
                if found.is_none() {
                    self.lost(rev, &path);
                }
                Some((path, found?))
            })
            .collect()
    }

    fn renames(&self, base: &str, tree: &Tree) -> BTreeMap<String, String> {
        let mut args = vec!["diff", "-M", "-l0", "--name-status", "--diff-filter=R", "--no-relative", "-z", base];
        if let Tree::Commit(rev) = tree {
            args.push(rev);
        }
        args.push("--");
        let out = git(self.root, History::AsShown, &args).unwrap_or_else(|| {
            self.cannot_read(match tree {
                Tree::Worktree => format!("git cannot read the renamed files since {base}"),
                Tree::Commit(rev) => format!("git cannot read the renamed files between {base} and {rev}"),
            });
            Vec::new()
        });
        let fields: Vec<String> = out.split(|b| *b == 0).map(|p| String::from_utf8_lossy(p).into_owned()).collect();
        let prefix = self.prefix();
        fields.as_chunks::<3>().0.iter().map(|pair| (in_project(&prefix, &pair[1]), in_project(&prefix, &pair[2]))).collect()
    }

    fn prefix(&self) -> String {
        let (prefix, doubt) = self.place.get_or_init(|| tree::place(self.root));
        if let Some(why) = doubt {
            self.cannot_read(why.clone());
        }
        prefix.clone()
    }

    fn page_paths(&self, tree: &Tree, files: &BTreeSet<String>) -> Vec<String> {
        let mut paths: BTreeSet<String> = files.iter().filter(|f| f.starts_with(PAGE_DIR)).cloned().collect();
        if matches!(tree, Tree::Worktree) {
            let entries = std::fs::read_dir(self.root.join(PAGE_DIR)).into_iter().flatten().flatten();
            paths.extend(entries.filter_map(|e| e.file_name().into_string().ok()).map(|name| format!("{PAGE_DIR}/{name}")));
        }
        paths.into_iter().collect()
    }

    fn odd_pages(&self, tree: &Tree) {
        let is_page = |name: &str| name.strip_prefix(PAGE_DIR).and_then(|rest| rest.strip_prefix('/')).is_some_and(|name| !name.contains('/') && name.ends_with(".md"));
        let odd: Vec<String> = match tree {
            Tree::Commit(rev) => {
                let prefix = self.prefix();
                let listing = self.listing(rev);
                listing.iter().flat_map(|listing| listing.odd_names()).filter_map(|path| path.strip_prefix(prefix.as_str())).map(str::to_string).collect()
            }
            Tree::Worktree => {
                let entries = std::fs::read_dir(self.root.join(PAGE_DIR)).into_iter().flatten().flatten();
                entries.map(|entry| entry.file_name()).filter(|name| name.to_str().is_none()).map(|name| format!("{PAGE_DIR}/{}", name.to_string_lossy())).collect()
            }
        };
        for path in odd.iter().filter(|path| is_page(path)) {
            self.unclear(tree, path, "has a file name that is no text");
        }
    }

    fn page_folder(&self, tree: &Tree, files: &BTreeSet<String>) {
        if let Tree::Commit(rev) = tree
            && let Some(listing) = self.listing(rev)
            && let Some(full) = self.in_tree(PAGE_DIR)
        {
            match listing.locate(&full) {
                Located::Absent | Located::Folder => {}
                Located::Files(_) => self.unclear(tree, PAGE_DIR, "is a file, no folder"),
                Located::Module => self.unclear(tree, PAGE_DIR, "is in a submodule"),
                Located::Unclear(why) => self.unclear(tree, PAGE_DIR, why),
            }
        }
        for path in files {
            let Some((name, _)) = path.strip_prefix(PAGE_DIR).and_then(|p| p.strip_prefix('/')).and_then(|p| p.split_once('/')) else { continue };
            if name.ends_with(".md") && name != "README.md" {
                self.unclear(tree, &format!("{PAGE_DIR}/{name}"), "is a folder, no file");
            }
        }
    }

    fn config_value(&self, tree: &Tree) -> Option<Value> {
        let text = self.read(tree, CONFIG)?;
        let value: Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
            Ok(value) => value,
            Err(e) => {
                self.unclear(tree, CONFIG, &format!("is not JSON: {e}"));
                return None;
            }
        };
        if !value.is_object() {
            self.unclear(tree, CONFIG, "is no JSON object");
            return None;
        }
        if let Err(why) = config::parse(value.get("verify")) {
            self.unclear(tree, CONFIG, &format!("does not parse: {why}"));
        }
        Some(value)
    }

    fn pages(&self, tree: &Tree, files: &BTreeSet<String>) -> Pages {
        self.page_folder(tree, files);
        self.odd_pages(tree);
        let paths = self.page_paths(tree, files).into_iter().filter(|path| page_name(path).is_some()).collect();
        let mut pages: Pages = self.texts(tree, paths).into_iter().filter_map(|(path, text)| Some((page_name(&path)?.to_string(), map::parse(&text)))).collect();
        if matches!(tree, Tree::Worktree) {
            pages.extend(self.oversized(files));
        }
        pages
    }

    fn oversized(&self, files: &BTreeSet<String>) -> Pages {
        self.page_paths(&Tree::Worktree, files)
            .into_iter()
            .filter_map(|path| {
                let name = page_name(&path)?;
                let meta = std::fs::metadata(self.root.join(&path)).ok().filter(std::fs::Metadata::is_file)?;
                let why = format!("the page is {}", over_read_limit(meta.len())?);
                Some((name.to_string(), map::Page { entries: Vec::new(), body: Body::Invalid(why) }))
            })
            .collect()
    }

    fn graph(&self, tree: &Tree, files: &BTreeSet<String>) -> (packages::Graph, Vec<String>) {
        let mut manifests = self.texts(tree, files.iter().filter(|f| packages::is_manifest(f)).cloned().collect());
        manifests.sort_unstable();
        let prefix = self.prefix();
        let seeds: Vec<(String, String)> = manifests.into_iter().filter_map(|(path, text)| Some((self.in_tree(&path)?, text))).collect();
        let (graph, unresolved) = packages::build(&seeds, &View { checkout: self, tree, tops: OnceCell::new() });
        let graph = graph.moved(|dir| shown(&prefix, dir));
        let mut unreadable = Vec::new();
        for (path, why) in unresolved {
            let path = shown(&prefix, &path);
            if matches!(tree, Tree::Commit(_)) {
                self.unclear(tree, &path, &why);
            }
            unreadable.push(path);
        }
        (graph, unreadable)
    }

    fn real(&self, tree: &Tree, path: &str) -> String {
        if !path.split('/').any(|part| part == "..") {
            return path.to_string();
        }
        let found = match tree {
            Tree::Commit(rev) => match self.followed(rev, path) {
                Some(Followed::At(full)) => Some(from_project(&self.prefix(), &full)),
                _ => None,
            },
            Tree::Worktree => self.root.canonicalize().ok().and_then(|root| crate::path_identity::strip_root_lexical(&self.root.join(path).canonicalize().ok()?, &root)?.to_str().map(str::to_string)),
        };
        found.unwrap_or_else(|| path.to_string())
    }

    fn folder_of(&self, graph: &packages::Graph, name: &str) -> Option<String> {
        let prefix = self.prefix();
        let dir = graph.dir_of(name)?;
        let full = match dir {
            ".." => String::new(),
            _ => dir.strip_prefix("../").map_or_else(|| format!("{prefix}{dir}"), str::to_string),
        };
        Some(from_project(&prefix, &full))
    }

    fn worktree_listing(&self) -> Option<Rc<Listing>> {
        let top = self.top();
        self.listed.borrow_mut().entry(String::new()).or_insert_with(|| Listing::of_worktree(&top).map(Rc::new)).clone()
    }

    fn top(&self) -> PathBuf {
        let mut top = self.root.canonicalize().unwrap_or_else(|_| self.root.to_path_buf());
        for _ in self.prefix().split('/').filter(|part| !part.is_empty()) {
            top.pop();
        }
        top
    }

    fn changed(&self, base: &str, committed: bool) -> Result<(String, Vec<String>), String> {
        let change = test_impact::changed_files(self.root, base, committed)?;
        let prefix = self.prefix();
        let files = change.files.iter().map(|f| in_project(&prefix, f)).collect();
        Ok((change.base, files))
    }

    fn repository_paths(&self, files: &[String]) -> Vec<String> {
        let prefix = self.prefix();
        let paths: BTreeSet<String> = files.iter().map(|f| f.strip_prefix("../").map_or_else(|| format!("{prefix}{f}"), str::to_string)).collect();
        paths.into_iter().collect()
    }

    fn base_and_changes(&self, request: &Request) -> Result<(Option<String>, Vec<String>), Refusal> {
        let committed = request.stage != Stage::Quick;
        let defaults = if request.base.is_none() { crate::verbs::verdict::default_refs(self.root) } else { Vec::new() };
        let found = match &request.base {
            Some(base) => Some(self.changed(base, committed).map_err(Refusal::usage)?),
            None => defaults.iter().find_map(|base| self.changed(base, committed).ok()),
        };
        if found.is_none() {
            for base in defaults.iter().filter(|base| self.commit(base).is_some()) {
                let name = base.trim_start_matches("refs/heads/").trim_start_matches("refs/remotes/");
                self.cannot_read(format!("git cannot read the files that changed since {name}"));
            }
        }
        match (&request.files, found) {
            (Some(files), found) => {
                let files = files.iter().map(|f| f.trim().trim_start_matches("./").to_string()).filter(|f| !f.is_empty()).collect();
                Ok((found.map(|(base, _)| base), files))
            }
            (None, Some((base, files))) => Ok((Some(base), files)),
            (None, None) if request.stage == Stage::Full => Ok((None, Vec::new())),
            (None, None) => Err(Refusal::usage("no main branch to compare with: give --base <ref> or --files <a,b>".to_string())),
        }
    }
}

pub(crate) fn way_out(why: &str, defaults: &BTreeSet<String>, bases: &[String]) -> String {
    let at = |base: &&String| why.contains(&format!("at {base}"));
    let way = if defaults.iter().any(|base| at(&base)) {
        "; it is a part of the default branch, so it blocks each branch: a person repairs it on the default branch itself".to_string()
    } else if let Some(base) = bases.iter().find(at) {
        format!("; it is a part of the base {base}, so it blocks each build that is measured against that base: a person repairs it on the branch that holds that commit")
    } else {
        return why.to_string();
    };
    format!("{why}{way}; a plan that was locked before the repair stays unverified, so then make a new plan with a new request id (bee verdict plan lock)")
}

fn over_read_limit(size: u64) -> Option<String> {
    (size > READ_LIMIT).then(|| format!("{size} bytes, over the read limit of {READ_LIMIT} bytes"))
}

fn page_name(path: &str) -> Option<&str> {
    let name = path.strip_prefix(PAGE_DIR)?.strip_prefix('/')?.strip_suffix(".md")?;
    (!name.contains('/') && name != "README").then_some(name)
}

fn next_blob(rest: &mut &[u8]) -> Option<Vec<u8>> {
    let end = rest.iter().position(|b| *b == b'\n')?;
    let header = String::from_utf8_lossy(&rest[..end]).into_owned();
    *rest = &rest[end + 1..];
    if header.ends_with(" missing") || header.ends_with(" ambiguous") {
        return None;
    }
    let mut words = header.rsplit(' ');
    let size: usize = words.next()?.parse().ok()?;
    let kind = words.next()?;
    let body = rest.get(..size)?.to_vec();
    *rest = rest.get(size + 1..)?;
    (kind == "blob").then_some(body)
}

fn shown(prefix: &str, path: &str) -> String {
    match prefix.trim_end_matches('/') {
        "" => path.to_string(),
        own if own == path => String::new(),
        _ if path.is_empty() => "..".to_string(),
        _ => in_project(prefix, path),
    }
}

fn from_project(prefix: &str, full: &str) -> String {
    let own: Vec<&str> = prefix.split('/').filter(|part| !part.is_empty()).collect();
    let there: Vec<&str> = full.split('/').filter(|part| !part.is_empty()).collect();
    let shared = own.iter().zip(&there).take_while(|(a, b)| a == b).count();
    std::iter::repeat_n("..", own.len() - shared).chain(there[shared..].iter().copied()).collect::<Vec<_>>().join("/")
}

struct View<'c, 'a> {
    checkout: &'c Checkout<'a>,
    tree: &'c Tree,
    tops: OnceCell<Vec<PathBuf>>,
}

impl View<'_, '_> {
    fn listing(&self) -> Option<Rc<Listing>> {
        match self.tree {
            Tree::Commit(rev) => self.checkout.listing(rev),
            Tree::Worktree => self.checkout.worktree_listing(),
        }
    }
}

impl packages::Source for View<'_, '_> {
    fn kind(&self, path: &str) -> packages::Kind {
        if path.is_empty() {
            return packages::Kind::Folder;
        }
        match self.listing().map(|listing| match listing.locate(path) {
            Located::Folder => packages::Kind::Folder,
            Located::Files(_) | Located::Unclear(_) => packages::Kind::File,
            Located::Absent | Located::Module => packages::Kind::Absent,
        }) {
            Some(kind) => kind,
            None => packages::Kind::Absent,
        }
    }

    fn link(&self, path: &str) -> packages::Link {
        let Some(listing) = self.listing() else { return packages::Link::Lost };
        let Some(oid) = listing.link(path) else { return packages::Link::No };
        let target = match self.tree {
            Tree::Commit(_) => git(self.checkout.root, History::AsCommitted, &["cat-file", "blob", oid]).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
            Tree::Worktree => std::fs::read_link(self.checkout.top().join(path)).ok().and_then(|to| to.to_str().map(str::to_string)),
        };
        target.map_or(packages::Link::Lost, packages::Link::To)
    }

    fn manifest(&self, path: &str) -> packages::Manifest {
        let Some(listing) = self.listing() else { return packages::Manifest::Unclear };
        if matches!(listing.locate(path), Located::Absent | Located::Module) {
            return packages::Manifest::Absent;
        }
        let at = shown(&self.checkout.prefix(), path);
        let bytes = match self.tree {
            Tree::Commit(rev) => self.checkout.at_commit(self.tree, rev, &at, path, true),
            Tree::Worktree => std::fs::read(self.checkout.top().join(path)).map_err(|_| self.checkout.unclear(self.tree, &at, "cannot be read")).ok(),
        };
        bytes.and_then(|bytes| self.checkout.text_of(self.tree, &at, bytes)).map_or(packages::Manifest::Unclear, packages::Manifest::Text)
    }

    fn outside(&self) -> Vec<(String, String)> {
        let prefix = self.checkout.prefix();
        let Some(listing) = self.listing().filter(|_| !prefix.is_empty()) else { return Vec::new() };
        let found = listing.paths().filter(|path| !path.starts_with(&prefix) && path.ends_with("package.json") && packages::is_manifest(path));
        match self.tree {
            Tree::Commit(rev) => {
                let asked = found
                    .filter_map(|path| match listing.locate(path) {
                        Located::Files(oids) => Some(oids.into_iter().map(|oid| (path.clone(), oid.to_string()))),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                self.checkout.blobs(rev, asked).into_iter().map(|(path, bytes)| (path, String::from_utf8_lossy(&bytes).into_owned())).collect()
            }
            Tree::Worktree => found.filter_map(|path| Some((path.clone(), std::fs::read_to_string(self.checkout.top().join(path)).ok()?))).collect(),
        }
    }

    fn left_out(&self, path: &str) -> bool {
        if self.listing().is_some_and(|listing| matches!(listing.locate(path), Located::Module)) {
            return true;
        }
        let folder = format!("{}/", self.checkout.top().join(path).display());
        git(self.checkout.root, History::AsShown, &["check-ignore", "-q", "--no-index", "--", &folder]).is_some()
    }

    fn tops(&self) -> Vec<PathBuf> {
        self.tops
            .get_or_init(|| {
                let own = self.checkout.top();
                let main = self
                    .checkout
                    .git_text(&["rev-parse", "--path-format=absolute", "--git-common-dir"])
                    .and_then(|dir| Path::new(&dir).parent().map(Path::to_path_buf))
                    .filter(|main| *main != own);
                std::iter::once(own).chain(main).collect()
            })
            .clone()
    }
}

fn in_project(prefix: &str, path: &str) -> String {
    path.strip_prefix(prefix).map_or_else(|| format!("../{path}"), str::to_string)
}

#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) kind: &'static str,
    pub(crate) message: String,
}

impl Refusal {
    fn usage(message: String) -> Refusal {
        Refusal { kind: "usage", message }
    }
}

fn config_of(root: &Path) -> Result<config::Config, Refusal> {
    config::parse(crate::state::read_config_value(root).get("verify")).map_err(|message| Refusal { kind: "invalid_config", message })
}

pub(crate) fn config_problem(merged: &Value) -> Option<String> {
    config::parse(merged.get("verify")).err()
}

pub(crate) fn feature_map_problem(merged: &Value) -> Option<String> {
    lifecycle::config_problem(merged)
}

fn tests(checkout: &Checkout, base: Option<&str>, changed: &[String], files_given: bool) -> Tests {
    let root = checkout.root;
    let listed = |selection, commands, reason, requested| Tests { selection, commands, reason, requested, state: None, reused_from: None };
    let Some(declared) = test_runner::declared_test_commands(root) else {
        return listed("nothing", Vec::new(), Some("the project declares no test command".to_string()), false);
    };
    let selected = match base {
        Some(base) if files_given => test_runner::affected_among(root, base.to_string(), checkout.repository_paths(changed)),
        Some(base) => test_runner::affected(root, base),
        None => {
            let raw = crate::state::read_config_value(root);
            let requested = raw.as_object().is_some_and(|config| test_impact::full_is_requested(config, &checkout.repository_paths(changed)));
            return listed("full", declared, Some("the base cannot be read".to_string()), requested);
        }
    };
    match selected {
        None => listed("nothing", Vec::new(), None, false),
        Some(found) => {
            let selection = if found.full_reason.is_some() { "full" } else { "affected" };
            listed(selection, found.commands().to_vec(), found.full_reason.clone(), found.requested)
        }
    }
}

pub(crate) fn plan_for(root: &Path, request: &Request) -> Result<Report, Refusal> {
    plan_in(root, request, None)
}

pub(crate) fn plan_written(root: &Path, request: &Request) -> Result<Report, Refusal> {
    plan_drafted(root, request, Some(Tree::Worktree), None)
}

#[allow(dead_code)]
pub(crate) fn plan_over(root: &Path, request: &Request, drafted: &Pages) -> Result<Report, Refusal> {
    plan_drafted(root, request, None, Some(drafted))
}

fn static_starts(root: &Path, command: &str) -> BTreeSet<map::Start> {
    let checkout = Checkout::new(root);
    let read = |path: &str| checkout.script(&Tree::Worktree, path);
    let matching = |glob: &str| matching(&checkout.files(&Tree::Worktree), glob);
    let real = |path: &str| checkout.real(&Tree::Worktree, path);
    cost::scan(command, &Project { read: &read, package_dir: &|_| None, matching: &matching, real: &real }).into_iter().map(|sign| sign.start).collect()
}

fn matching(files: &BTreeSet<String>, glob: &str) -> Vec<String> {
    let patterns = map::patterns(Some(vec![glob.to_string()])).unwrap_or_default();
    files.iter().filter(|f| map::any_match(&patterns, f)).cloned().collect()
}

fn local_config(root: &Path) -> Option<String> {
    let layers = config_layers::build_layers(root, config_layers::global_config_dir().as_deref(), CorruptPolicy::FailOpen);
    let with = config_layers::merge_layers(&layers);
    let without = config_layers::merge_layers(&layers.into_iter().filter(|(layer, _)| *layer != Layer::Local).collect());
    let changed: Vec<&str> = ["commands", "test_impact", "verify"].into_iter().filter(|key| with.get(*key) != without.get(*key)).collect();
    (!changed.is_empty()).then(|| format!("local_config: .bee/config.local.json changes {}", changed.join(", ")))
}

fn driver(candidate: &Pages, files: &BTreeSet<String>, ended: &BTreeSet<(String, String)>) -> Option<plan::Item> {
    let unchecked = |name: &str, page: &map::Page| match &page.body {
        Body::NoData => true,
        Body::Block(block) => block.behaviors.iter().any(|b| b.checks.is_empty() && !ended.contains(&(name.to_string(), b.id.clone()))),
        Body::Invalid(_) => false,
    };
    let bare: Vec<&str> = candidate.iter().filter(|(name, page)| unchecked(name, page)).map(|(name, _)| name.as_str()).collect();
    if bare.is_empty() {
        return None;
    }
    let home = PAGE_DIR.rsplit_once('/').map_or("", |(dir, _)| dir);
    let scripts: Vec<&String> = files.iter().filter(|f| f.strip_prefix(home).and_then(|f| f.strip_prefix('/')).is_some_and(|f| f.starts_with("control-") && !f.contains('/'))).collect();
    let run = match scripts.as_slice() {
        [one] => format!("./{one} drive --full"),
        _ => String::new(),
    };
    Some(plan::Item {
        feature: None,
        behavior: "drive".to_string(),
        entry: None,
        criteria: Vec::new(),
        check: "drive-full".to_string(),
        method: Some(map::Method::E2e),
        run,
        observe: Some(format!("the pages with a behavior that no check covers: {}", bare.join(", "))),
        why: plan::Why { hit: plan::Hit::Full, file: None, packages: Vec::new(), reference: None },
        cost: plan::ItemCost { secs: None, starts: None, basis: "unknown".to_string() },
        state: plan::State::Planned,
        actual_ms: None,
        exit: None,
        evidence: Vec::new(),
        reused_from: None,
        spec: plan::Spec { expect: Vec::new(), timeout_secs: None, ready: None, risk: None },
    })
}

fn main_pages(root: &Path) -> Pages {
    let checkout = Checkout::new(root);
    let Some(rev) = crate::verbs::verdict::default_tip(root) else { return Pages::new() };
    let tree = Tree::Commit(rev);
    checkout.pages(&tree, &checkout.files(&tree))
}

fn base_required(checkout: &Checkout, base: &str) -> Vec<config::Required> {
    let value = checkout.config_value(&Tree::Commit(base.to_string()));
    value.and_then(|value| config::parse(value.get("verify")).ok()).map(|config| config.required).unwrap_or_default()
}

struct At<'a> {
    tree: Tree,
    base: Option<&'a str>,
    drafted: Option<&'a Pages>,
}

struct Assembled {
    planned: plan::Plan,
    few_checks: Vec<String>,
    candidate: Pages,
    candidate_files: BTreeSet<String>,
}

fn assemble(checkout: &Checkout, at: &At, stage: Stage, changed: &[String], config: &config::Config) -> Assembled {
    let candidate_files = checkout.files(&at.tree);
    checkout.config_value(&at.tree);
    let mut candidate = checkout.pages(&at.tree, &candidate_files);
    candidate.extend(at.drafted.into_iter().flatten().map(|(name, page)| (name.clone(), page.clone())));
    let (candidate_graph, mut unreadable) = checkout.graph(&at.tree, &candidate_files);
    let (base_files, base_pages, base_graph) = match at.base {
        Some(rev) => {
            let was = Tree::Commit(rev.to_string());
            let files = checkout.files(&was);
            let pages = checkout.pages(&was, &files);
            let (graph, broken) = checkout.graph(&was, &files);
            unreadable.extend(broken);
            (files, pages, graph)
        }
        None => Default::default(),
    };
    let graph = candidate_graph.union(base_graph);
    let package_dir = |name: &str| checkout.folder_of(&graph, name);
    let read = |path: &str| checkout.script(&at.tree, path);
    let real = |path: &str| checkout.real(&at.tree, path);
    let seen: RefCell<BTreeMap<String, Vec<cost::Sign>>> = RefCell::default();
    let scan = |command: &str| {
        seen.borrow_mut()
            .entry(command.to_string())
            .or_insert_with(|| cost::scan(command, &Project { read: &read, package_dir: &package_dir, matching: &|glob| matching(&candidate_files, glob), real: &real }))
            .clone()
    };
    let content = |side: Side, path: &str| match side {
        Side::Candidate => checkout.bytes(&at.tree, path),
        Side::Base => at.base.and_then(|rev| checkout.bytes(&Tree::Commit(rev.to_string()), path)),
    };
    let cells = match (stage, at.base) {
        (Stage::Quick, _) | (_, None) => Vec::new(),
        (_, Some(base)) => feature_cells(checkout, base, &at.tree),
    };
    let committed = match &at.tree {
        Tree::Commit(rev) => Some(rev.as_str()),
        Tree::Worktree => None,
    };
    let requested = lifecycle::unproven_requests(checkout, &cells, &candidate, &base_pages, committed);
    let few_checks = lifecycle::few_checks(&candidate, &cells.iter().filter_map(|cell| cell["feature"].as_str()).collect());
    let outward = |command: &str| lifecycle::outward(command, &Project { read: &read, package_dir: &package_dir, matching: &|glob| matching(&candidate_files, glob), real: &real }).is_some();
    let renames = at.base.map(|rev| checkout.renames(rev, &at.tree)).unwrap_or_default();
    let within = |file: &str| symbols::within(checkout.root, file);
    let now = |file: &str| match &at.tree {
        Tree::Worktree => symbols::read_within(checkout.root, file),
        Tree::Commit(rev) if within(file) => checkout.committed(rev, file),
        Tree::Commit(_) => symbols::Text::Outside,
    };
    let edited: BTreeSet<String> = changed.iter().cloned().collect();
    let followed: RefCell<BTreeMap<String, symbols::Follow>> = RefCell::default();
    let follow = |entry: &map::Entry| {
        let touched = edited.contains(&entry.file) || renames.contains_key(&entry.file);
        let Some(rev) = at.base.filter(|_| touched) else { return symbols::Follow::Holds };
        let before = |file: &str| checkout.committed(rev, file);
        let sides = symbols::Sides { before: &before, now: &now, renames: &renames, changed: &edited };
        followed.borrow_mut().entry(entry.label()).or_insert_with(|| symbols::follow(&entry.file, entry.symbol.as_deref(), &sides)).clone()
    };
    let was_required = at.base.map(|rev| base_required(checkout, rev)).unwrap_or_default();
    let mut planned = plan::plan(&Input {
        base_required: &was_required,
        outward: at.base.map(|_| &outward as &dyn Fn(&str) -> bool),
        stage,
        changed,
        base: &base_pages,
        candidate: &candidate,
        graph: &graph,
        candidate_files: &candidate_files,
        base_files: &base_files,
        renames: &renames,
        config,
        scan: &scan,
        content: &content,
        follow: &follow,
        within: &within,
    });
    planned.gaps.extend(requested.into_iter().map(|missing| {
        Gap::new(GapKind::RequestMissing, missing.feature.as_deref(), missing.behavior.as_deref(), missing.detail)
    }));
    for expect in planned.planned.iter().flat_map(|item| &item.spec.expect) {
        if let map::Expect::SameAs(file) = expect {
            let file = packages::join("", file);
            for rev in committed.into_iter().chain(at.base) {
                checkout.bytes(&Tree::Commit(rev.to_string()), &file);
            }
        }
    }
    unreadable.sort();
    unreadable.dedup();
    planned.gaps.extend(unreadable.into_iter().map(|file| {
        let mut gap = Gap::new(GapKind::NoData, None, None, "the package manifest cannot be read".to_string()).on(&file);
        gap.open = true;
        gap
    }));
    Assembled { planned, few_checks, candidate, candidate_files }
}

fn feature_cells(checkout: &Checkout, base: &str, tree: &Tree) -> Vec<Value> {
    let root = checkout.root;
    let main = match crate::roots::resolve_store_root_worktree(root) {
        crate::roots::RootsWt::Go(roots) => roots.main_root(),
        _ => root.to_path_buf(),
    };
    let head = match tree {
        Tree::Commit(rev) => rev.as_str(),
        Tree::Worktree => "HEAD",
    };
    let range = format!("{base}..{head}");
    let log = git(root, History::AsCommitted, &["log", "--format=%B", &range]).map(|out| String::from_utf8_lossy(&out).into_owned()).unwrap_or_else(|| {
        checkout.cannot_read(format!("git cannot read the commit messages between {base} and {head}"));
        String::new()
    });
    let named = log.lines().filter_map(|line| line.strip_prefix("cell: ").or_else(|| line.strip_prefix("bee-map: ")));
    let mut features: BTreeSet<String> = named.filter_map(|id| crate::verbs::cells::read_cell(&main, id.trim()).ok().flatten()).filter_map(|cell| cell["feature"].as_str().map(str::to_string)).collect();
    features.extend(crate::state::read_state_brief(&main).feature.as_str().map(str::to_string));
    unclear_cells(checkout, &main, log.lines().filter_map(|line| line.strip_prefix("cell: ").or_else(|| line.strip_prefix("bee-map: "))));
    features.iter().flat_map(|feature| crate::verbs::cells::list_cells(&main, Some(feature), Some("capped")).unwrap_or_default()).collect()
}

fn unclear_cells<'a>(checkout: &Checkout, main: &Path, named: impl Iterator<Item = &'a str>) {
    let cells = main.join(".bee").join("cells");
    let listed = |dir: &Path| match std::fs::read_dir(dir) {
        Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
        Err(e) => {
            if !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) {
                checkout.doubts.borrow_mut().insert(verdict::line(main, dir, &format!("cannot be listed: {e}")));
            }
            Vec::new()
        }
    };
    let mut files: Vec<PathBuf> = listed(&cells).into_iter().filter(|path| path.extension().is_some_and(|kind| kind == "json") && !path.is_dir()).collect();
    let archives = listed(&cells.join("archive"));
    for id in named {
        files.extend(archives.iter().map(|archive| archive.join(format!("{}.json", id.trim()))));
    }
    for file in files {
        if let Err(why) = verdict::object(&file) {
            checkout.doubts.borrow_mut().insert(verdict::line(main, &file, &why));
        }
    }
}

#[allow(dead_code)]
pub(crate) fn entry_points(root: &Path, feature: &str, behavior: &str) -> Vec<Entry> {
    let checkout = Checkout::new(root);
    let pages = checkout.pages(&Tree::Worktree, &checkout.files(&Tree::Worktree));
    match pages.get(feature).map(|page| &page.body) {
        Some(Body::Block(block)) => block.behaviors.iter().find(|b| b.id == behavior).map(|b| map::entry_points(b).to_vec()).unwrap_or_default(),
        Some(Body::NoData | Body::Invalid(_)) | None => Vec::new(),
    }
}

pub(crate) fn has_map(root: &Path, base: Option<&str>, commit: &str) -> bool {
    let checkout = Checkout::new(root);
    [Some(commit), base].into_iter().flatten().any(|rev| {
        let tree = Tree::Commit(rev.to_string());
        let pages = checkout.pages(&tree, &checkout.files(&tree));
        pages.values().any(|page| !matches!(page.body, Body::NoData)) || checkout.unread_count() > 0
    })
}

pub(crate) fn add_items(planned: &mut Vec<Item>, more: Vec<Item>) {
    for mut item in more {
        let identity = duty_identity(&item);
        if let Some(kept) = planned.iter_mut().find(|kept| duty_identity(kept) == identity) {
            if item.state == plan::State::Missing(plan::Gone::RunRefused) {
                kept.state = item.state;
            }
            continue;
        }
        let taken = |check: &str| planned.iter().any(|p| p.feature == item.feature && p.behavior == item.behavior && p.check == check);
        if taken(&item.check) {
            let plain = record::plain_check(&item.check).to_string();
            let mut name = format!("{plain}@trusted");
            let mut next = 2;
            while taken(&name) {
                name = format!("{plain}@trusted{next}");
                next += 1;
            }
            item.check = name;
        }
        planned.push(item);
    }
}

pub(crate) struct Duties {
    pub(crate) items: Vec<Item>,
    pub(crate) gaps: Vec<Gap>,
    pub(crate) from_base: BTreeSet<(Option<String>, String, String)>,
    pub(crate) unread: Vec<String>,
    pub(crate) doubts: Vec<String>,
}

pub(crate) fn duties_at(root: &Path, base: Option<&str>, commit: &str, changed: &[String]) -> Result<Duties, String> {
    let checkout = Checkout::new(root);
    let mut settings = crate::state::read_config_value(root);
    if let Some(committed) = checkout.config_value(&Tree::Commit(commit.to_string())) {
        settings = crate::state::merge_config_overlay(&settings, &committed);
    }
    let config = config::parse(settings.get("verify")).map_err(|why| format!("invalid_config: {why}"))?;
    let at = At { tree: Tree::Commit(commit.to_string()), base, drafted: None };
    let planned = assemble(&checkout, &at, Stage::Affected, changed, &config).planned;
    Ok(Duties { items: planned.planned, gaps: planned.gaps, from_base: planned.from_base, unread: checkout.unread(), doubts: checkout.doubts.borrow().iter().cloned().collect() })
}

fn plan_in(root: &Path, request: &Request, candidate: Option<Tree>) -> Result<Report, Refusal> {
    plan_drafted(root, request, candidate, None)
}

fn plan_drafted(root: &Path, request: &Request, candidate: Option<Tree>, drafted: Option<&Pages>) -> Result<Report, Refusal> {
    let config = config_of(root)?;
    let checkout = Checkout::new(root);
    let (base, changed) = checkout.base_and_changes(request)?;
    let commit = checkout.commit("HEAD");
    let tree = candidate.unwrap_or_else(|| match (&request.stage, &commit) {
        (Stage::Affected | Stage::Full, Some(head)) => Tree::Commit(head.clone()),
        _ => Tree::Worktree,
    });
    let at = At { tree, base: base.as_deref(), drafted };
    let Assembled { mut planned, few_checks, candidate, candidate_files } = assemble(&checkout, &at, request.stage, &changed, &config);
    if request.stage == Stage::Full {
        planned.planned.extend(driver(&candidate, &candidate_files, &planned.ended));
    }
    let has_block = candidate.values().any(|p| matches!(p.body, Body::Block(_)));
    let state = match (has_block, planned.gaps.is_empty()) {
        (false, _) => MapState::Missing,
        (true, false) => MapState::Gaps,
        (true, true) => MapState::Ok,
    };
    let mut runs = BTreeSet::new();
    let planned_secs = planned.planned.iter().filter(|i| runs.insert(i.run.clone())).filter_map(|i| i.cost.secs).sum();
    let tests = (request.stage == Stage::Affected).then(|| tests(&checkout, base.as_deref(), &changed, request.files.is_some()));
    let over = (request.stage == Stage::Affected && planned_secs > config.budget.affected_secs)
        .then(|| format!("over_affected_budget: the planned checks take {planned_secs}s, the budget is {}s", config.budget.affected_secs));
    Ok(Report {
        schema: SCHEMA,
        stage: request.stage.word(),
        kind: request.stage,
        run_id: None,
        project: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        base,
        trusted_base: Vec::new(),
        default_bases: BTreeSet::new(),
        commit,
        snapshot: None,
        files: planned.files,
        map: MapReport { state, gaps: planned.gaps },
        references: None,
        planned: planned.planned,
        deferred: planned.deferred,
        tests,
        missing: Vec::new(),
        cost: CostReport { planned_secs, actual_ms: None, environments: BTreeMap::new() },
        conclusion: None,
        reasons: over.into_iter().chain(local_config(root)).collect(),
        map_approval: (),
        next: Vec::new(),
        few_checks,
        unread: checkout.unread(),
        resources: None,
        limits: &LIMITS,
        policy: config.budget,
        bee_version: crate::version::BEE_VERSION,
    })
}

fn upkeep_for(root: &Path, store: &Path, base: Option<String>) -> Result<Report, Refusal> {
    let mut report = plan_in(root, &Request { stage: Stage::Full, base, files: None }, Some(Tree::Worktree))?;
    let checkout = Checkout::new(root);
    let files = checkout.files(&Tree::Worktree);
    for gap in upkeep::quality(&checkout.pages(&Tree::Worktree, &files)) {
        if !report.map.gaps.contains(&gap) {
            report.map.gaps.push(gap);
        }
    }
    report.map.gaps.retain(|g| g.kind != GapKind::Unmapped);
    if !report.map.gaps.is_empty() && matches!(report.map.state, MapState::Ok) {
        report.map.state = MapState::Gaps;
    }
    let full = upkeep::newest_full(store);
    let failed = full.as_ref().map(|run| run.failed.clone()).unwrap_or_default();
    let due = crate::verbs::upkeep_group::verify_due_codes(store);
    report.next = upkeep::steps(&report.map.gaps, &failed, !due.is_empty());
    report.conclusion = Some(if !failed.is_empty() {
        Conclusion::Regression
    } else if !report.map.gaps.is_empty() {
        Conclusion::ChangesNeeded
    } else {
        Conclusion::Clean
    });
    match &full {
        Some(run) => {
            report.run_id = Some(run.run_id.clone());
            report.reasons.extend(failed.iter().map(|what| format!("failed in full run {}: {what}", run.run_id)));
        }
        None => report.reasons.push("no full result is recorded".to_string()),
    }
    report.reasons.extend(due.into_iter().map(|code| format!("upkeep due: {code}")));
    Ok(report)
}

fn item_line(item: &Item) -> String {
    let secs = item.cost.secs.map_or_else(|| "?s".to_string(), |s| format!("{s}s"));
    let reason = match item.state.words() {
        ("planned", _) => String::new(),
        (state, why) => format!("  {state}{}", why.map_or_else(String::new, |w| format!(": {w}"))),
    };
    let basis = if item.cost.basis == "declared" { String::new() } else { format!("  cost {}", item.cost.basis) };
    let observe = item.observe.as_deref().map_or_else(String::new, |o| format!("\n    observe: {o}"));
    format!("  {}  {}  {secs}{reason}{basis}\n    run: {}{observe}", item.name(), item.why.text(), item.run)
}

fn text(report: &Report) -> String {
    let base = report.base.as_deref().map_or("none", |b| b.get(..12).unwrap_or(b));
    let mut lines = vec![format!("verify stage {}: base {base}, {} changed file(s)", report.stage, report.files.len())];
    if let Some(conclusion) = report.conclusion {
        lines.push(format!("conclusion: {}", conclusion.word()));
        lines.extend(report.reasons.iter().map(|r| format!("  {r}")));
    }
    for (title, items) in [("planned", &report.planned), ("deferred", &report.deferred)] {
        lines.push(format!("{title}: {}", items.len()));
        lines.extend(items.iter().map(item_line));
    }
    if let Some(asked) = &report.references {
        lines.push(format!("references: {} changed declaration(s) asked, the queries took {} ms", asked.declarations, asked.elapsed_ms));
    }
    lines.push(format!("gaps: {}", report.map.gaps.len()));
    lines.extend(report.map.gaps.iter().map(|gap| {
        let at: Vec<&str> = [&gap.feature, &gap.behavior, &gap.file].into_iter().filter_map(|p| p.as_deref()).collect();
        format!("  {} {}: {}", gap.kind.word(), at.join("/"), gap.detail)
    }));
    if let Some(tests) = &report.tests {
        let reason = tests.reason.as_deref().map_or_else(String::new, |r| format!(" ({r})"));
        lines.push(format!("tests: {}{reason}", tests.selection));
        lines.extend(tests.commands.iter().map(|c| format!("  {c}")));
    }
    lines.extend(report.next.iter().map(|n| format!("next: {n}")));
    if let Some(run_id) = report.run_id.as_ref().filter(|_| report.snapshot.is_some()) {
        lines.push(format!("record: .bee/verdict-runs/{run_id}/record.json"));
    }
    lines.join("\n")
}

enum Cmd {
    Impact { stage: Stage, base: Option<String>, files: Option<Vec<String>> },
    Upkeep { base: Option<String> },
    Run(run::Options),
}

fn list(word: &str) -> Vec<String> {
    word.split(',').map(str::to_string).collect()
}

fn parse(args: &[OsString]) -> Option<(Cmd, bool)> {
    let words: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<_>>()?;
    let ["verify", verb @ ("impact" | "upkeep" | "quick" | "affected" | "full"), rest @ ..] = words.as_slice() else { return None };
    let (mut json, mut fresh, mut stage) = (false, false, Stage::Quick);
    let mut flags: BTreeMap<&str, String> = BTreeMap::new();
    let known: &[&str] = match *verb {
        "impact" => &["--base", "--stage", "--files"],
        "quick" => &["--base", "--files", "--check", "--reason"],
        "affected" => &["--base", "--request-id", "--with-full-tests", "--accept-map-change", "--approved-by"],
        _ => &["--base"],
    };
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        match *word {
            "--json" => json = true,
            "--fresh" if matches!(*verb, "affected" | "full") => fresh = true,
            flag if known.contains(&flag) => {
                let value = rest.next().filter(|v| !v.trim().is_empty())?;
                if flags.insert(flag, value.to_string()).is_some() && flag == "--check" {
                    return None;
                }
            }
            _ => return None,
        }
    }
    let mut take = |flag: &str| flags.remove(flag);
    let base = take("--base");
    let cmd = match *verb {
        "impact" => {
            if let Some(word) = take("--stage") {
                stage = Stage::parse(&word)?;
            }
            Cmd::Impact { stage, base, files: take("--files").map(|f| list(&f)) }
        }
        "upkeep" => Cmd::Upkeep { base },
        verb => {
            let stage = Stage::parse(verb)?;
            if stage == Stage::Affected && base.is_none() {
                return None;
            }
            let forced = match (take("--check"), take("--reason")) {
                (Some(check), Some(reason)) => Some((check, reason)),
                (None, None) => None,
                _ => return None,
            };
            let claim = match (take("--accept-map-change"), take("--approved-by")) {
                (Some(reason), Some(name)) => Some(run::Claim { reason, name }),
                (None, None) => None,
                _ => return None,
            };
            let files = take("--files").map(|f| list(&f));
            Cmd::Run(run::Options { stage, base, files, forced, request_id: take("--request-id"), full_tests: take("--with-full-tests"), fresh, claim })
        }
    };
    Some((cmd, json))
}

fn fail(kind: &str, message: &str, json: bool) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify_pretty(&json!({"schema": SCHEMA, "error": message, "kind": kind})));
    } else {
        eprintln!("bee verify: {message}");
    }
    ExitCode::from(EXIT_USAGE)
}

pub fn try_native(args: &[OsString], _t0: Instant) -> Option<ExitCode> {
    if let Some(words) = args.iter().map(|a| a.to_str()).collect::<Option<Vec<&str>>>()
        && let ["verify", "map", rest @ ..] = words.as_slice()
    {
        return Some(lifecycle::try_native(rest));
    }
    let Some((cmd, json)) = parse(args) else {
        let [group, verb, rest @ ..] = args else { return None };
        let known = group == "verify" && ["impact", "quick", "affected", "full", "upkeep"].iter().any(|v| verb == v);
        return known.then(|| fail("usage", "wrong or missing flags; see bee verify --help", rest.iter().any(|w| w == "--json")));
    };
    let cwd: Option<PathBuf> = std::env::current_dir().ok();
    let Some(RootsWt::Go(roots)) = cwd.map(|cwd| resolve_store_root_worktree(&cwd)) else {
        return Some(fail("usage", "no bee store here: run it inside a project with a .bee directory", json));
    };
    let outcome = match cmd {
        Cmd::Impact { stage, base, files } => plan_for(&roots.work_root, &Request { stage, base, files }).map(|mut report| {
            reference::add(&roots.work_root, &mut report);
            report
        }),
        Cmd::Upkeep { base } => upkeep_for(&roots.work_root, &roots.main_root(), base),
        Cmd::Run(options) => run::run(&roots.work_root, &roots.main_root(), options),
    };
    Some(match outcome.and_then(|report| {
        let value = serde_json::to_value(&report).map_err(|e| Refusal::usage(e.to_string()))?;
        println!("{}", if json { jsjson::stringify_pretty(&value) } else { text(&report) });
        Ok(ExitCode::from(report.conclusion.map_or(0, Conclusion::exit)))
    }) {
        Ok(code) => code,
        Err(refusal) => fail(refusal.kind, &refusal.message, json),
    })
}
