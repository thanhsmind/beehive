mod config;
mod cost;
mod map;
mod packages;
mod plan;
mod upkeep;

pub(crate) use config::{Budget, Stage};
pub(crate) use plan::{Gap, GapKind, Item};

use self::cost::Project;
use self::map::{Body, Start};
use self::plan::{Input, Pages};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::test_impact::{self, Selection};
use crate::verbs::verdict::{git, History, PAGE_DIR};
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const SCHEMA: &str = "bee-verify/1";
const EXIT_USAGE: u8 = 2;
const EXIT_REGRESSION: u8 = 1;
const EXIT_CHANGES_NEEDED: u8 = 3;
const READ_LIMIT: u64 = 1024 * 1024;
const DEFAULT_BASES: [&str; 3] = ["main", "origin/HEAD", "master"];
const LIMITS: [&str; 4] = [
    "Bee and the worker are one system user. A worker can write past each record.",
    "The cost scan knows the signs of a list. A program that starts a stack in compiled code is seen only while it runs, and only on Linux.",
    "The package graph knows JavaScript and Rust manifests.",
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
    Clean,
    Regression,
    ChangesNeeded,
}

impl Conclusion {
    fn exit(self) -> u8 {
        match self {
            Conclusion::Clean => 0,
            Conclusion::Regression => EXIT_REGRESSION,
            Conclusion::ChangesNeeded => EXIT_CHANGES_NEEDED,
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

#[derive(Debug, Serialize)]
pub(crate) struct Tests {
    pub(crate) selection: &'static str,
    pub(crate) commands: Vec<String>,
    pub(crate) reason: Option<String>,
    pub(crate) requested: bool,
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
    pub(crate) run_id: Option<String>,
    pub(crate) project: String,
    pub(crate) base: Option<String>,
    pub(crate) commit: Option<String>,
    pub(crate) snapshot: Option<String>,
    pub(crate) files: Vec<String>,
    pub(crate) map: MapReport,
    pub(crate) planned: Vec<Item>,
    pub(crate) deferred: Vec<Item>,
    pub(crate) tests: Option<Tests>,
    pub(crate) missing: Vec<Item>,
    pub(crate) cost: CostReport,
    pub(crate) conclusion: Option<Conclusion>,
    pub(crate) reasons: Vec<String>,
    pub(crate) next: Vec<String>,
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

struct Checkout<'a> {
    root: &'a Path,
}

impl Checkout<'_> {
    fn git_text(&self, args: &[&str]) -> Option<String> {
        git(self.root, History::AsShown, args).map(|out| String::from_utf8_lossy(&out).trim().to_string())
    }

    fn commit(&self, rev: &str) -> Option<String> {
        self.git_text(&["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")])
    }

    fn files(&self, tree: &Tree) -> BTreeSet<String> {
        let args: Vec<&str> = match tree {
            Tree::Worktree => vec!["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            Tree::Commit(rev) => vec!["ls-tree", "-r", "-z", "--name-only", rev],
        };
        let out = git(self.root, History::AsShown, &args).unwrap_or_default();
        out.split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .filter(|p| matches!(tree, Tree::Commit(_)) || self.root.join(p).symlink_metadata().is_ok())
            .collect()
    }

    fn read(&self, tree: &Tree, path: &str) -> Option<String> {
        let bytes = match tree {
            Tree::Worktree => {
                let full = self.root.join(path);
                let meta = std::fs::metadata(&full).ok()?;
                if !meta.is_file() || meta.len() > READ_LIMIT {
                    return None;
                }
                std::fs::read(full).ok()?
            }
            Tree::Commit(rev) => git(self.root, History::AsShown, &["cat-file", "blob", &format!("{rev}:./{path}")])?,
        };
        String::from_utf8(bytes).ok()
    }

    fn page_paths(&self, tree: &Tree, files: &BTreeSet<String>) -> Vec<String> {
        let mut paths: BTreeSet<String> = files.iter().filter(|f| f.starts_with(PAGE_DIR)).cloned().collect();
        if matches!(tree, Tree::Worktree) {
            let entries = std::fs::read_dir(self.root.join(PAGE_DIR)).into_iter().flatten().flatten();
            paths.extend(entries.filter_map(|e| e.file_name().into_string().ok()).map(|name| format!("{PAGE_DIR}/{name}")));
        }
        paths.into_iter().collect()
    }

    fn pages(&self, tree: &Tree, files: &BTreeSet<String>) -> Pages {
        self.page_paths(tree, files)
            .into_iter()
            .filter_map(|path| {
                let name = path.strip_prefix(PAGE_DIR)?.strip_prefix('/')?.strip_suffix(".md")?;
                if name.contains('/') || name == "README" {
                    return None;
                }
                Some((name.to_string(), map::parse(&self.read(tree, &path)?)))
            })
            .collect()
    }

    fn graph(&self, tree: &Tree, files: &BTreeSet<String>) -> (packages::Graph, Vec<String>) {
        let manifests: Vec<(String, String)> = files.iter().filter(|f| packages::is_manifest(f)).filter_map(|f| Some((f.clone(), self.read(tree, f)?))).collect();
        packages::build(&manifests)
    }

    fn changed(&self, base: &str, committed: bool) -> Result<(String, Vec<String>), String> {
        let change = test_impact::changed_files(self.root, base, committed)?;
        let prefix = self.git_text(&["rev-parse", "--show-prefix"]).unwrap_or_default();
        let files = change
            .files
            .into_iter()
            .map(|f| match f.strip_prefix(&prefix) {
                Some(own) => own.to_string(),
                None => format!("../{f}"),
            })
            .collect();
        Ok((change.base, files))
    }

    fn base_and_changes(&self, request: &Request) -> Result<(Option<String>, Vec<String>), Refusal> {
        let committed = request.stage != Stage::Quick;
        let found = match &request.base {
            Some(base) => Some(self.changed(base, committed).map_err(Refusal::usage)?),
            None => DEFAULT_BASES.iter().find_map(|base| self.changed(base, committed).ok()),
        };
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

fn tests(root: &Path, base: Option<&str>, changed: &[String]) -> Tests {
    let declared = crate::verbs::test_runner::declared_test_commands(root).unwrap_or_default();
    let raw = crate::state::read_config_value(root);
    let empty = serde_json::Map::new();
    let config = raw.as_object().unwrap_or(&empty);
    let requested = test_impact::full_is_requested(config, changed);
    let full = |reason: String| Tests { selection: "full", commands: declared.clone(), reason: Some(reason), requested };
    if declared.is_empty() {
        return Tests { selection: "nothing", commands: Vec::new(), reason: Some("the project declares no test command".to_string()), requested: false };
    }
    if base.is_none() {
        return full("the base cannot be read".to_string());
    }
    match test_impact::select(config, &declared, changed) {
        Selection::Nothing => Tests { selection: "nothing", commands: Vec::new(), reason: None, requested: false },
        Selection::Affected { commands } => Tests { selection: "affected", commands, reason: None, requested: false },
        Selection::Full { reason } => full(reason),
    }
}

pub(crate) fn plan_for(root: &Path, request: &Request) -> Result<Report, Refusal> {
    plan_in(root, request, None)
}

fn plan_in(root: &Path, request: &Request, candidate: Option<Tree>) -> Result<Report, Refusal> {
    let config = config_of(root)?;
    let checkout = Checkout { root };
    let (base, changed) = checkout.base_and_changes(request)?;
    let commit = checkout.commit("HEAD");
    let tree = candidate.unwrap_or_else(|| match (&request.stage, &commit) {
        (Stage::Affected | Stage::Full, Some(head)) => Tree::Commit(head.clone()),
        _ => Tree::Worktree,
    });
    let candidate_files = checkout.files(&tree);
    let candidate = checkout.pages(&tree, &candidate_files);
    let (candidate_graph, mut unreadable) = checkout.graph(&tree, &candidate_files);
    let (base_files, base_pages, base_graph) = match &base {
        Some(rev) => {
            let at = Tree::Commit(rev.clone());
            let files = checkout.files(&at);
            let pages = checkout.pages(&at, &files);
            let (graph, broken) = checkout.graph(&at, &files);
            unreadable.extend(broken);
            (files, pages, graph)
        }
        None => Default::default(),
    };
    let graph = candidate_graph.union(base_graph);
    let package_dir = |name: &str| graph.dir_of(name).map(str::to_string);
    let read = |path: &str| checkout.read(&tree, path);
    let seen: RefCell<BTreeMap<String, Vec<cost::Sign>>> = RefCell::default();
    let scan = |command: &str| {
        seen.borrow_mut()
            .entry(command.to_string())
            .or_insert_with(|| cost::scan(command, &Project { read: &read, package_dir: &package_dir }))
            .clone()
    };
    let mut planned = plan::plan(&Input {
        stage: request.stage,
        changed: &changed,
        base: &base_pages,
        candidate: &candidate,
        graph: &graph,
        candidate_files: &candidate_files,
        base_files: &base_files,
        config: &config,
        scan: &scan,
    });
    unreadable.sort();
    unreadable.dedup();
    planned.gaps.extend(unreadable.into_iter().map(|file| Gap { kind: GapKind::NoData, feature: None, behavior: None, detail: "the package manifest cannot be read".to_string(), file: Some(file) }));
    let has_block = candidate.values().any(|p| matches!(p.body, Body::Block(_)));
    let state = match (has_block, planned.gaps.is_empty()) {
        (false, _) => MapState::Missing,
        (true, false) => MapState::Gaps,
        (true, true) => MapState::Ok,
    };
    let mut runs = BTreeSet::new();
    let planned_secs = planned.planned.iter().filter(|i| runs.insert(i.run.clone())).filter_map(|i| i.cost.secs).sum();
    let tests = (request.stage == Stage::Affected).then(|| tests(root, base.as_deref(), &changed));
    Ok(Report {
        schema: SCHEMA,
        stage: request.stage.word(),
        run_id: None,
        project: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        base,
        commit,
        snapshot: None,
        files: planned.files,
        map: MapReport { state, gaps: planned.gaps },
        planned: planned.planned,
        deferred: planned.deferred,
        tests,
        missing: Vec::new(),
        cost: CostReport { planned_secs, actual_ms: None, environments: BTreeMap::new() },
        conclusion: None,
        reasons: Vec::new(),
        next: Vec::new(),
        resources: None,
        limits: &LIMITS,
        policy: config.budget,
        bee_version: crate::version::BEE_VERSION,
    })
}

fn upkeep_for(root: &Path, store: &Path, base: Option<String>) -> Result<Report, Refusal> {
    let mut report = plan_in(root, &Request { stage: Stage::Full, base, files: None }, Some(Tree::Worktree))?;
    let checkout = Checkout { root };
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
    report.reasons.extend(crate::verbs::upkeep_group::verify_due_codes(store).into_iter().map(|code| format!("upkeep due: {code}")));
    Ok(report)
}

fn item_line(item: &Item) -> String {
    let secs = item.cost.secs.map_or_else(|| "?s".to_string(), |s| format!("{s}s"));
    let reason = match &item.state {
        plan::State::Planned => String::new(),
        plan::State::Deferred(why) => format!("  deferred: {}", why.word()),
    };
    let basis = if item.cost.basis == "declared" { String::new() } else { format!("  cost {}", item.cost.basis) };
    let observe = item.observe.as_deref().map_or_else(String::new, |o| format!("\n    observe: {o}"));
    format!("  {}  {}  {secs}{reason}{basis}\n    run: {}{observe}", item.name(), item.why.text(), item.run)
}

fn text(report: &Report) -> String {
    let base = report.base.as_deref().map_or("none", |b| b.get(..12).unwrap_or(b));
    let mut lines = vec![format!("verify stage {}: base {base}, {} changed file(s)", report.stage, report.files.len())];
    if let Some(conclusion) = report.conclusion {
        let word = match conclusion {
            Conclusion::Clean => "clean",
            Conclusion::Regression => "regression",
            Conclusion::ChangesNeeded => "changes_needed",
        };
        lines.push(format!("conclusion: {word}"));
        lines.extend(report.reasons.iter().map(|r| format!("  {r}")));
    }
    for (title, items) in [("planned", &report.planned), ("deferred", &report.deferred)] {
        lines.push(format!("{title}: {}", items.len()));
        lines.extend(items.iter().map(item_line));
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
    lines.join("\n")
}

#[derive(Debug, PartialEq)]
enum Cmd {
    Impact { stage: Stage, base: Option<String>, files: Option<Vec<String>>, json: bool },
    Upkeep { base: Option<String>, json: bool },
}

fn parse(args: &[OsString]) -> Option<Cmd> {
    let words: Vec<&str> = args.iter().map(|a| a.to_str()).collect::<Option<_>>()?;
    let ["verify", verb @ ("impact" | "upkeep"), rest @ ..] = words.as_slice() else { return None };
    let (mut json, mut stage, mut base, mut files) = (false, Stage::Quick, None, None);
    let mut rest = rest.iter();
    while let Some(word) = rest.next() {
        match *word {
            "--json" => json = true,
            "--base" => base = Some(rest.next()?.to_string()),
            "--stage" if *verb == "impact" => stage = Stage::parse(rest.next()?)?,
            "--files" if *verb == "impact" => files = Some(rest.next()?.split(',').map(str::to_string).collect()),
            _ => return None,
        }
    }
    Some(if *verb == "impact" { Cmd::Impact { stage, base, files, json } } else { Cmd::Upkeep { base, json } })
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
    let cmd = parse(args)?;
    let json = match &cmd {
        Cmd::Impact { json, .. } | Cmd::Upkeep { json, .. } => *json,
    };
    let cwd: Option<PathBuf> = std::env::current_dir().ok();
    let Some(RootsWt::Go(roots)) = cwd.map(|cwd| resolve_store_root_worktree(&cwd)) else {
        return Some(fail("usage", "no bee store here: run it inside a project with a .bee directory", json));
    };
    let outcome = match cmd {
        Cmd::Impact { stage, base, files, .. } => plan_for(&roots.work_root, &Request { stage, base, files }),
        Cmd::Upkeep { base, .. } => upkeep_for(&roots.work_root, &roots.main_root(), base),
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
