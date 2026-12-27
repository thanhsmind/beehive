mod apply;
mod draft;
mod edit;
mod proposal;
mod state;
mod survey;
mod swap;
pub(crate) mod symbols;

pub(crate) use super::cost::outward;
pub(crate) use apply::{complete_writes, restore, undo, Saved};
pub(crate) use swap::{present as swap_present, put as swap_put, take as swap_take, unopened as swap_unopened, Put};
#[allow(unused_imports)]
pub(crate) use draft::{Draft, Rule};
#[allow(unused_imports)]
pub(crate) use edit::{merge_pages, Act, Action, Conflict, MapGap, Note, NOTE_ONLY};
pub(crate) use proposal::Proposal;
pub(crate) use state::{Baseline, BehaviorState, State};
pub(crate) use survey::Area;

use super::cost::Project;
use super::decided;
use super::map::{self, Body};
use super::plan::Pages;
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::verdict::{git, History, PAGE_DIR};
use apply::{Part, Plan, Scope, Tree, Written};
use proposal::{End, Origin};
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

const SCHEMA: &str = "bee-map/1";
const EXIT_FAILED_WRITE: u8 = 1;
const EXIT_OPEN: u8 = 3;
const LIMITS: [&str; 3] = [
    "Bee sees a change made outside bee only when bee runs again.",
    "Bee and the agent are one system user. An agent can write a decision or edit a page by hand.",
    "The draft takes the words of the cell. Bee cannot tell if they are the words of the owner.",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum WriteMode {
    Auto,
    Off,
}

fn mode_of(config: &Value) -> Result<WriteMode, String> {
    let section = &config["feature_map"];
    if !(section.is_null() || section.is_object()) {
        return Err("feature_map must be an object".to_string());
    }
    match &section["write"] {
        Value::Null => Ok(WriteMode::Auto),
        Value::String(word) if word == "auto" => Ok(WriteMode::Auto),
        Value::String(word) if word == "off" => Ok(WriteMode::Off),
        other => Err(format!("feature_map.write must be \"auto\" or \"off\", not {other}")),
    }
}

pub(crate) fn write_mode(root: &Path) -> Result<WriteMode, String> {
    mode_of(&crate::state::read_config_value(root))
}

pub(crate) fn config_problem(merged: &Value) -> Option<String> {
    mode_of(merged).err()
}

fn main_of(tree: &Path) -> PathBuf {
    match resolve_store_root_worktree(tree) {
        RootsWt::Go(roots) => roots.main_root(),
        _ => tree.to_path_buf(),
    }
}

type GraphInputs = (BTreeSet<String>, Vec<Option<Vec<u8>>>);

thread_local! {
    static GRAPHS: RefCell<BTreeMap<PathBuf, (GraphInputs, Rc<super::packages::Graph>)>> = const { RefCell::new(BTreeMap::new()) };
}

fn graph_of(root: &Path, tree: &Tree) -> Rc<super::packages::Graph> {
    let manifests = tree.files.iter().filter(|f| super::packages::is_manifest(f)).map(|f| std::fs::read(root.join(f)).ok()).collect();
    let inputs: GraphInputs = (tree.files.clone(), manifests);
    let held = GRAPHS.with_borrow(|graphs| graphs.get(root).filter(|(of, _)| *of == inputs).map(|(_, graph)| graph.clone()));
    held.unwrap_or_else(|| {
        let graph = Rc::new(super::Checkout::new(root).graph(&super::Tree::Worktree, &tree.files).0);
        GRAPHS.with_borrow_mut(|graphs| graphs.insert(root.to_path_buf(), (inputs, graph.clone())));
        graph
    })
}

fn outward_in(root: &Path, tree: &Tree, command: &str) -> Option<String> {
    let checkout = super::Checkout::new(root);
    let graph = graph_of(root, tree);
    let read = |path: &str| checkout.script(&super::Tree::Worktree, path);
    let package_dir = |name: &str| checkout.folder_of(&graph, name);
    let matching = |glob: &str| super::matching(&tree.files, glob);
    let real = |path: &str| checkout.real(&super::Tree::Worktree, path);
    outward(command, &Project { read: &read, package_dir: &package_dir, matching: &matching, real: &real }).map(str::to_string)
}

fn draft_in(root: &Path, tree: &Tree, facts: &draft::CellFacts, files: &[String]) -> Option<Draft> {
    let graph = graph_of(root, tree);
    draft::draft(facts, files, &draft::Ground { pages: &tree.pages, titles: &tree.titles, graph: &graph })
}

fn cell_part(draft: &Draft) -> Part {
    Part { origin: Origin::Cell(draft.cell.clone()), page: draft.page.clone(), title: draft.title.clone(), proposal: draft.proposal.clone() }
}

fn report_part(proposal: Proposal, fallback: Option<&str>) -> Result<Part, String> {
    let Some(page) = proposal.feature.as_ref().map(|f| f.to_string()).or_else(|| fallback.map(str::to_string)) else {
        return Err(proposal::refused("feature: the proposal names no feature; add \"feature\": \"<name>\""));
    };
    let title = proposal.title.clone().unwrap_or_else(|| page.replace('-', " "));
    Ok(Part { origin: Origin::Report, page, title, proposal })
}

fn own_ids(map: &Value, page: Option<&str>) -> Result<Value, String> {
    let mut map = map.clone();
    let own = map["feature"].as_str().or(page).unwrap_or_default().to_string();
    for behavior in map.get_mut("behaviors").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some((at, id)) = behavior["id"].as_str().and_then(|text| text.split_once('/')).map(|(at, id)| (at.to_string(), id.to_string())) else { continue };
        if at != own {
            return Err(format!("behavior id \"{at}/{id}\" names the page {at}, and this map is for the page {own}: write \"{id}\""));
        }
        behavior["id"] = Value::String(id);
    }
    Ok(map)
}

fn reported(map: &Value, page: Option<&str>) -> Result<Part, String> {
    own_ids(map, page)
        .map_err(|why| proposal::refused(&why))
        .and_then(|map| proposal::parse(&map))
        .and_then(|proposal| report_part(proposal, page))
        .map_err(|why| format!("invalid_proposal in the report: {why}"))
}

fn outside_entry(root: &Path, proposal: &Proposal) -> Option<String> {
    let mut entries = proposal.behaviors.iter().flat_map(|b| &b.entry_points);
    let found = entries.find(|entry| !symbols::within(root, &entry.file))?;
    Some(proposal::refused(&format!("entry_points file \"{}\" leads outside the project: give a path from the project root", found.file)))
}

pub(crate) fn parse_proposal(value: &Value) -> Result<Proposal, String> {
    let proposal = proposal::parse(value)?;
    let here = std::env::current_dir().ok().map(|cwd| resolve_store_root_worktree(&cwd));
    match here {
        Some(RootsWt::Go(roots)) => outside_entry(&roots.work_root, &proposal).map_or(Ok(proposal), Err),
        _ => Ok(proposal),
    }
}

struct Run<'a> {
    root: &'a Path,
    apply: bool,
    skill: bool,
    repair: bool,
    moves: bool,
    index: bool,
}

struct Ran {
    plan: Plan,
    written: Written,
    pages: BTreeSet<String>,
}

fn pages_of(parts: &[Part]) -> BTreeSet<String> {
    parts
        .iter()
        .flat_map(|part| {
            let decided = part.proposal.decided.iter().filter(|d| matches!(part.origin, Origin::Cell(_)) && d.change == End::Retire);
            std::iter::once(part.page.clone()).chain(decided.map(|d| d.behavior.feature.to_string()))
        })
        .collect()
}

fn renew_tokens(plan: &mut Plan, after: &Plan) {
    for action in plan.actions.iter_mut().filter(|a| a.action == Act::NeedsDecision) {
        let now = after.actions.iter().find(|a| a.action == Act::NeedsDecision && a.feature == action.feature && a.behavior == action.behavior && a.fields == action.fields);
        if let Some(now) = now {
            action.token = now.token.clone();
        }
    }
    for gap in &mut plan.gaps {
        let Note::Waits { fields, token } = &gap.note else { continue };
        let now = after.gaps.iter().find_map(|other| match &other.note {
            Note::Waits { fields: same, token: new } if other.feature == gap.feature && other.behavior == gap.behavior && same == fields && new != token => Some(other.clone()),
            _ => None,
        });
        if let Some(now) = now {
            *gap = now;
        }
    }
}

fn run(request: &Run, parts: &dyn Fn(&Tree) -> Result<Vec<Part>, String>, extra: &BTreeSet<String>) -> Result<Ran, String> {
    let root = request.root;
    let writes = request.apply && write_mode(root)? == WriteMode::Auto;
    let held = writes.then(|| apply::hold(root)).transpose();
    let tree = apply::read(root);
    let parts = parts(&tree)?;
    let mut covered = decided::logged(&main_of(root), root);
    covered.extend(extra.iter().cloned());
    let moved = if request.moves { apply::moved(root, &tree) } else { BTreeMap::new() };
    let refused = |command: &str| outward_in(root, &tree, command);
    let index = request.index && (!tree.pages.is_empty() || !parts.is_empty() || request.skill);
    let scope = Scope { parts: &parts, covered: &covered, outward: &refused, skill: request.skill, index, moved: &moved, follow: request.moves };
    let mut plan = apply::plan(root, &tree, &scope);
    let written = match &held {
        Err(why) => Written { failed: Some(why.clone()), ..Written::default() },
        Ok(_) if writes && (request.repair || !plan.changes.is_empty()) => apply::write(root, &plan),
        Ok(_) => Written::default(),
    };
    if writes && written.failed.is_none() {
        for action in &mut plan.actions {
            action.written = matches!(action.action, Act::Create | Act::Update | Act::Deprecate);
        }
    }
    if !written.saved.is_empty() {
        renew_tokens(&mut plan, &apply::plan(root, &apply::read(root), &scope));
    }
    drop(held);
    Ok(Ran { plan, written, pages: pages_of(&parts) })
}

#[allow(dead_code)]
#[derive(Debug, Default)]
pub(crate) struct Seed {
    pub(crate) files: Vec<String>,
    pub(crate) written: Vec<String>,
}

#[allow(dead_code)]
pub(crate) fn seed_for(root: &Path, apply_it: bool) -> Result<Seed, String> {
    if write_mode(root)? == WriteMode::Off {
        return Ok(Seed::default());
    }
    let missing: Vec<String> = [apply::skill_path(), apply::index_path()].into_iter().filter(|p| std::fs::symlink_metadata(root.join(p)).is_err()).collect();
    if !apply_it || missing.is_empty() {
        return Ok(Seed { files: missing, written: Vec::new() });
    }
    let guard = apply::hold(root)?;
    let tree = apply::read(root);
    let none = BTreeSet::new();
    let moved = BTreeMap::new();
    let refused = |_: &str| None;
    let mut plan = apply::plan(root, &tree, &Scope { parts: &[], covered: &none, outward: &refused, skill: true, index: true, moved: &moved, follow: false });
    plan.changes.retain(|path, _| missing.contains(path));
    let written = apply::write(root, &plan);
    drop(guard);
    match written.failed {
        Some(why) => Err(why),
        None => Ok(Seed { files: missing, written: written.saved.into_iter().map(|s| s.path).collect() }),
    }
}

pub(crate) fn draft_for(root: &Path, cell: &Value, files: &[String]) -> Result<Option<Draft>, String> {
    let facts = draft::facts(cell)?;
    Ok(draft_in(root, &apply::read(root), &facts, files))
}

fn tokens_of(root: &Path, tree: &Tree, draft: &Draft) -> Vec<(String, String)> {
    let asked: Vec<&proposal::Decided> = draft.proposal.decided.iter().collect();
    if asked.is_empty() {
        return Vec::new();
    }
    let covered = decided::logged(&main_of(root), root);
    let refused = |command: &str| outward_in(root, tree, command);
    let moved = BTreeMap::new();
    let parts = [cell_part(draft)];
    let plan = apply::plan(root, tree, &Scope { parts: &parts, covered: &covered, outward: &refused, skill: false, index: false, moved: &moved, follow: false });
    plan.actions
        .into_iter()
        .filter(|a| a.action == Act::NeedsDecision)
        .filter_map(|a| {
            let wanted = asked.iter().find(|d| {
                let retired = a.fields == ["criteria"] && a.token.as_ref().is_some_and(|t| !t.contains('>'));
                d.behavior.feature.as_str() == a.feature && Some(d.behavior.behavior.as_str()) == a.behavior.as_deref() && (d.change == End::Retire) == retired
            })?;
            Some((a.token?, wanted.why.trim().to_string()))
        })
        .collect()
}

pub(crate) fn decided_for(root: &Path, draft: &Draft) -> Vec<(String, String)> {
    tokens_of(root, &apply::read(root), draft)
}

pub(crate) struct Preview {
    pub(crate) pages: Pages,
    pub(crate) page: Option<map::Page>,
    pub(crate) action: &'static str,
    pub(crate) dead_checks: Vec<MapGap>,
}

impl Preview {
    pub(crate) fn behavior(&self, id: &str) -> Option<&map::Behavior> {
        match &self.page.as_ref()?.body {
            Body::Block(block) => block.behaviors.iter().find(|b| b.id == id),
            Body::NoData | Body::Invalid(_) => None,
        }
    }

    pub(crate) fn unknown(&self, wanted: &proposal::Behavior) -> Vec<&'static str> {
        let held = self.behavior(wanted.id.as_str());
        [
            ("line", held.and_then(|b| b.line.as_ref()).is_none() && wanted.line.is_none()),
            ("result", held.and_then(|b| b.result.as_ref()).is_none() && wanted.result.is_none()),
            ("risk", held.and_then(|b| b.risk).is_none() && wanted.risk.is_none()),
            ("check", held.is_none_or(|b| b.checks.is_empty()) && wanted.checks.is_empty()),
        ]
        .into_iter()
        .filter_map(|(name, gone)| gone.then_some(name))
        .collect()
    }
}

pub(crate) fn preview(root: &Path, draft: &Draft) -> Preview {
    let tree = apply::read(root);
    let mut covered = decided::logged(&main_of(root), root);
    covered.extend(tokens_of(root, &tree, draft).into_iter().map(|(token, _)| token));
    let refused = |command: &str| outward_in(root, &tree, command);
    let moved = BTreeMap::new();
    let parts = [cell_part(draft)];
    let plan = apply::plan(root, &tree, &Scope { parts: &parts, covered: &covered, outward: &refused, skill: false, index: false, moved: &moved, follow: false });
    let pages: Pages = plan.texts().map(|(name, text)| (name.to_string(), map::parse(text))).collect();
    let has = |wanted: Act| plan.actions.iter().any(|a| a.feature == draft.page && a.action == wanted);
    let action = if has(Act::Blocked) {
        "blocked"
    } else if has(Act::NeedsDecision) {
        "needs_decision"
    } else if draft.new_page {
        "create"
    } else if has(Act::Create) || has(Act::Update) {
        "update"
    } else {
        "keep"
    };
    let page = pages.get(&draft.page).or_else(|| tree.pages.get(&draft.page)).cloned();
    let dead_checks = plan.gaps.into_iter().filter(|gap| gap.note == Note::DeadCheck).collect();
    Preview { pages, page, action, dead_checks }
}

pub(crate) fn map_action(root: &Path, cell: &Value, files: &[String]) -> Option<Value> {
    let draft = draft_for(root, cell, files).ok().flatten()?;
    let preview = preview(root, &draft);
    let unknown: BTreeSet<&str> = draft.proposal.behaviors.iter().flat_map(|b| preview.unknown(b)).collect();
    let missing: Vec<&str> = ["line", "result", "risk", "check"].into_iter().filter(|name| unknown.contains(name)).collect();
    let mut out = json!({"action": preview.action, "page": draft.page, "rule": draft.rule, "missing": missing});
    if !preview.dead_checks.is_empty() {
        out["gaps"] = json!(preview.dead_checks);
    }
    if let Some(reuse) = reuse_of(&apply::read(root).pages, &draft, cell, files) {
        out["reuse"] = reuse;
    }
    Some(out)
}

fn reuse_of(pages: &Pages, draft: &Draft, cell: &Value, files: &[String]) -> Option<Value> {
    let Body::Block(block) = &pages.get(&draft.page)?.body else { return None };
    let live = || block.behaviors.iter().filter(|b| !b.criteria.iter().any(|c| c.starts_with("deprecated:")));
    let first = live().next()?.id.as_str();
    let kept = if live().count() == 1 { first } else { "<present id>" };
    let new: Vec<&str> = draft.proposal.behaviors.iter().map(|b| b.id.as_str()).filter(|id| !block.behaviors.iter().any(|b| b.id == *id)).collect();
    if new.is_empty() {
        return None;
    }
    let present: Vec<Value> = live().take(PRESENT).map(|b| json!({"id": b.id, "line": b.line})).collect();
    let file = files.iter().find(|file| crate::verbs::test_impact::is_code_path(file)).map_or("<file>", String::as_str);
    let patch = json!({"map": {"feature": draft.page, "behaviors": [{"id": kept, "entry_points": [{"file": file}]}]}});
    let id = cell["id"].as_str().unwrap_or("<id>");
    let update = format!("bee cells update --id {id} --stdin, with {patch}");
    let fix = if cell["status"] == "claimed" {
        let worker = cell["trace"]["worker"].as_str().unwrap_or("<worker>");
        format!("bee cells unclaim --id {id}, then {update}, then bee cells claim --id {id} --worker {worker}, then bee dispatch prepare for this cell again, before a worker starts")
    } else {
        update
    };
    Some(json!({
        "new": new,
        "present": present,
        "rule": "a new id is only for a new behavior; when the request shows a present behavior at one more way in, keep its id and add the entry point",
        "fix": fix,
    }))
}

fn keyed(behavior: &map::Behavior, key: &str) -> bool {
    behavior.criteria.iter().any(|line| line.strip_prefix(key).is_some_and(|rest| rest.starts_with(':')))
}

fn blocks_of(pages: &Pages) -> impl Iterator<Item = (&String, &map::Block)> {
    pages.iter().filter_map(|(name, page)| match &page.body {
        Body::Block(block) => Some((name, block)),
        Body::NoData | Body::Invalid(_) => None,
    })
}

pub(crate) const STARTED: &str = "started";
const PRESENT: usize = 8;

fn mapped_keys(cell: &Value) -> Vec<String> {
    if !cell["trace"]["map"].is_object() {
        return Vec::new();
    }
    match draft::facts(cell) {
        Ok(facts) if facts.role == draft::Role::Code => draft::keys(&facts).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn once_held(checkout: &super::Checkout, history: History, from: &[&str], key: &str) -> Option<(String, map::Behavior)> {
    let root = checkout.root;
    let needle = format!("-S{key}:");
    let mut args = vec!["log", "-n", "20", "--format=%H", needle.as_str()];
    args.extend(from);
    args.extend(["--", PAGE_DIR]);
    let Some(log) = git(root, history, &args) else {
        checkout.cannot_read(format!("git cannot search the history of {PAGE_DIR} for {key}"));
        return None;
    };
    String::from_utf8_lossy(&log).lines().find_map(|commit| {
        let tree = super::Tree::Commit(commit.to_string());
        let pages = checkout.pages(&tree, &checkout.files(&tree));
        blocks_of(&pages).find_map(|(name, block)| Some((name.clone(), block.behaviors.iter().find(|b| keyed(b, key))?.clone())))
    })
}

fn default_states(root: &Path, committed: Option<&str>) -> Vec<String> {
    let Some(commit) = committed else { return crate::verbs::verdict::default_tip(root).into_iter().collect() };
    let trusted = crate::verbs::verdict::trusted_base(root, commit);
    if trusted.missing.is_some() {
        return Vec::new();
    }
    trusted.bases
}

fn dropped_at(checkout: &super::Checkout, state: &str, key: &str) -> bool {
    let unread = checkout.unread_count();
    let tree = super::Tree::Commit(state.to_string());
    let pages = checkout.pages(&tree, &checkout.files(&tree));
    let unreadable = pages.values().any(|page| matches!(page.body, Body::Invalid(_)));
    let holds = blocks_of(&pages).any(|(_, block)| block.behaviors.iter().any(|b| keyed(b, key)));
    let was_held = !holds && once_held(checkout, History::AsCommitted, &["--first-parent", state], key).is_some();
    !unreadable && was_held && checkout.unread_count() == unread
}

fn whole_history(root: &Path) -> bool {
    git(root, History::AsCommitted, &["rev-parse", "--is-shallow-repository"]).is_some_and(|out| String::from_utf8_lossy(&out).trim() == "false")
}

fn unwritten(pages: &Pages, cells: &[Value]) -> Vec<(String, String)> {
    cells
        .iter()
        .filter(|cell| cell["status"] == "capped")
        .flat_map(|cell| mapped_keys(cell).into_iter().map(move |key| (cell["id"].as_str().unwrap_or("").to_string(), key)))
        .filter(|(_, key)| !blocks_of(pages).any(|(_, block)| block.behaviors.iter().any(|b| keyed(b, key))))
        .collect()
}

pub(crate) fn repair_command(cell: &str) -> String {
    format!("bee verify map --cell {cell} --apply")
}

fn open_in(root: &Path, pages: &Pages, cells: &[Value]) -> Vec<(String, String)> {
    if unwritten(pages, cells).is_empty() {
        return Vec::new();
    }
    unproven_requests(&super::Checkout::new(root), cells, pages, &super::main_pages(root), None).into_iter().map(|u| (u.cell, u.detail)).collect()
}

pub(crate) fn open_requests(root: &Path, cells: &[Value]) -> Vec<(String, String)> {
    if unwritten(&Pages::new(), cells).is_empty() {
        return Vec::new();
    }
    open_in(root, &apply::read(root).pages, cells)
}

pub(crate) struct Unproven {
    cell: String,
    pub(crate) feature: Option<String>,
    pub(crate) behavior: Option<String>,
    pub(crate) detail: String,
}

pub(super) fn unproven_requests(checkout: &super::Checkout, cells: &[Value], candidate: &Pages, base: &Pages, committed: Option<&str>) -> Vec<Unproven> {
    let root = checkout.root;
    let mut out = Vec::new();
    let open = unwritten(candidate, cells);
    let states = if open.is_empty() || !whole_history(root) { Vec::new() } else { default_states(root, committed) };
    for (cell, key) in open {
        if !states.is_empty() && states.iter().all(|state| dropped_at(checkout, state, &key)) {
            continue;
        }
        let Some((page, was)) = once_held(checkout, History::AsShown, &[], &key) else {
            out.push(Unproven { feature: None, behavior: None, detail: format!("no behavior holds the criterion {key} of the capped cell {cell}; run `{}`", repair_command(&cell)), cell });
            continue;
        };
        if decided::ended_in(base, &page, &was.id) {
            continue;
        }
        let now = blocks_of(candidate).find(|(name, _)| **name == page).and_then(|(_, block)| block.behaviors.iter().find(|b| b.id == was.id));
        let token = now.map_or_else(|| decided::Token::lost(&page, &was), |now| decided::Token::changed(&page, &was, now));
        out.push(Unproven { feature: Some(page), behavior: Some(was.id.clone()), detail: format!("the criterion {key} of the capped cell {cell} is gone; run `{}`; token {token}", repair_command(&cell)), cell });
    }
    out
}

pub(crate) const PROVE_EACH: &str = "give each criterion that no check shows its own check, a refused right too; when the present checks show them all, there is nothing to do";

pub(crate) fn few_checks(pages: &Pages, features: &BTreeSet<&str>) -> Vec<String> {
    let own = |line: &str| line.split_once('/').is_some_and(|(feature, rest)| features.contains(feature) && rest.contains('#'));
    blocks_of(pages)
        .flat_map(|(name, block)| block.behaviors.iter().map(move |b| (name, b)))
        .filter_map(|(name, b)| {
            let live = b.criteria.iter().filter(|c| !c.starts_with("deprecated:")).count();
            let mine: Vec<&str> = b.criteria.iter().map(String::as_str).filter(|c| own(c)).collect();
            let few = !b.checks.is_empty() && !mine.is_empty() && live == b.criteria.len() && live > b.checks.len();
            few.then(|| format!("{name}/{} has {live} criteria and {} check(s): {}", b.id, b.checks.len(), mine.join(" | ")))
        })
        .collect()
}

pub(crate) fn few_checks_now(root: &Path, feature: &str) -> Vec<String> {
    few_checks(&apply::read(root).pages, &BTreeSet::from([feature]))
}

pub(crate) struct Closing {
    pub(crate) states: Vec<(String, String, String)>,
    pub(crate) open: Vec<String>,
}

fn of_feature(root: &Path, tree: &Tree, feature: &str, cells: &[Value]) -> Vec<BehaviorState> {
    let prefix = format!("{feature}/");
    let mut mine: BTreeSet<(&str, &str)> = blocks_of(&tree.pages)
        .flat_map(|(name, block)| block.behaviors.iter().filter(|b| b.criteria.iter().any(|c| c.starts_with(&prefix))).map(move |b| (name.as_str(), b.id.as_str())))
        .collect();
    let applied = cells.iter().flat_map(|cell| cell["trace"]["map"]["actions"].as_array().into_iter().flatten());
    mine.extend(applied.filter_map(|action| Some((action["feature"].as_str()?, action["behavior"].as_str()?))));
    let (_, behaviors) = state::states(root, &main_of(root), &tree.pages, &tree.files, None);
    behaviors.into_iter().filter(|b| mine.contains(&(b.feature.as_str(), b.behavior.as_str()))).collect()
}

pub(crate) fn owed(root: &Path, feature: &str, cells: &[Value]) -> Vec<(String, String)> {
    let tree = apply::read(root);
    let missing = open_in(root, &tree.pages, cells).into_iter().map(|(cell, detail)| (format!("cell {cell}"), detail));
    of_feature(root, &tree, feature, cells)
        .into_iter()
        .filter(|b| !matches!(b.state, State::Verified | State::Deprecated))
        .map(|b| {
            let checked = blocks_of(&tree.pages).any(|(name, block)| *name == b.feature && block.behaviors.iter().any(|held| held.id == b.behavior && !held.checks.is_empty()));
            let bare = (!checked).then(|| "no check".to_string());
            let why: Vec<String> = bare.into_iter().chain(b.reasons.into_iter().filter(|r| checked || !r.starts_with("no check"))).collect();
            (format!("{}/{}", b.feature, b.behavior), why.join("; "))
        })
        .chain(missing)
        .collect()
}

pub(crate) fn closing(root: &Path, feature: &str, cells: &[Value]) -> Closing {
    let tree = apply::read(root);
    let behaviors = of_feature(root, &tree, feature, cells);
    let word = |state: State| serde_json::to_value(state).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let states: Vec<(String, String, String)> = behaviors.iter().map(|b| (b.feature.clone(), b.behavior.clone(), word(b.state))).collect();
    let mut open: Vec<String> = states.iter().filter(|(_, _, s)| s == "discovered" || s == "stale").map(|(feature, behavior, _)| format!("{feature}/{behavior} is not current")).collect();
    let waiting = |cell: &Value| cell["trace"]["map"]["pending"].as_str().filter(|why| *why != STARTED).map(str::to_string);
    open.extend(cells.iter().filter_map(|cell| Some(format!("cell {}: {}", cell["id"].as_str()?, waiting(cell)?))));
    open.extend(open_in(root, &tree.pages, cells).into_iter().map(|(_, detail)| detail));
    Closing { states, open }
}

#[derive(Debug, Default)]
pub(crate) struct Applied {
    pub(crate) actions: Vec<Action>,
    pub(crate) files: Vec<String>,
    pub(crate) saved: Vec<Saved>,
    pub(crate) pending: Option<String>,
    pub(crate) dead_checks: Vec<MapGap>,
}

pub(crate) fn apply_for_cell(root: &Path, cell: &Value, files_changed: &[String], report_map: Option<&Value>) -> Applied {
    let pending = |why: String| Applied { pending: Some(why), ..Applied::default() };
    let facts = match draft::facts(cell) {
        Ok(facts) => facts,
        Err(why) => return pending(format!("invalid_proposal: {why}")),
    };
    if facts.role == draft::Role::Test {
        let waits = facts.map.is_some() || report_map.is_some();
        return Applied { pending: waits.then(|| "a test cell does not write at the cap: apply its map with `bee verify map --proposal <file> --apply`".to_string()), ..Applied::default() };
    }
    let mode = match write_mode(root) {
        Ok(mode) => mode,
        Err(why) => return pending(why),
    };
    let invalid = RefCell::new(None);
    let parts = |tree: &Tree| {
        let mut parts = Vec::new();
        let mut drafted = draft_in(root, tree, &facts, files_changed);
        let page = drafted.as_ref().map(|d| d.page.clone());
        let given = match report_map.filter(|_| !facts.cleanup).map(|map| reported(map, page.as_deref())) {
            Some(Ok(part)) => match outside_entry(root, &part.proposal) {
                Some(why) => {
                    *invalid.borrow_mut() = Some(format!("invalid_proposal in the report: {why}"));
                    None
                }
                None => Some(part),
            },
            Some(Err(why)) => {
                *invalid.borrow_mut() = Some(why);
                None
            }
            None => None,
        };
        if let Some(drafted) = &mut drafted {
            draft::draft_entries(root, &tree.pages, drafted, files_changed, given.as_ref().map(|part| &part.proposal));
        }
        parts.extend(drafted.as_ref().map(cell_part));
        parts.extend(given);
        Ok(parts)
    };
    let request = Run { root, apply: facts.approved, skill: false, repair: false, moves: true, index: !facts.cleanup };
    let ran = match run(&request, &parts, &BTreeSet::new()) {
        Ok(ran) => ran,
        Err(why) => return pending(why),
    };
    let open = ran.plan.actions.iter().any(|a| matches!(a.action, Act::NeedsDecision | Act::Blocked));
    let idle = facts.cleanup && ran.plan.actions.is_empty();
    let held = ran.written.failed.clone().or_else(|| {
        if mode == WriteMode::Off && !idle {
            Some("feature_map.write is off".to_string())
        } else if !facts.approved && !idle {
            Some("the cell is not approved".to_string())
        } else {
            open.then(|| "a part of the map waits for a decision or is blocked".to_string())
        }
    });
    let unapplied = report_map.filter(|_| facts.cleanup).map(|_| "a cell with behavior_change false and no map does not write the report map: apply it with `bee verify map --proposal <file> --apply`".to_string());
    let reasons: Vec<String> = [invalid.into_inner(), unapplied, held].into_iter().flatten().collect();
    let pending = (!reasons.is_empty()).then(|| reasons.join("; "));
    let files = ran.written.saved.iter().map(|s| s.path.clone()).collect();
    let dead_checks = ran.plan.gaps.into_iter().filter(|gap| gap.note == Note::DeadCheck).collect();
    Applied { actions: ran.plan.actions, files, saved: ran.written.saved, pending, dead_checks }
}

#[derive(Debug, Serialize)]
pub(crate) struct Overview {
    pub(crate) pages: usize,
    pub(crate) open_gaps: usize,
    pub(crate) stale: Vec<String>,
    pub(crate) baseline: Baseline,
    pub(crate) behaviors: Vec<BehaviorState>,
    pub(crate) next: String,
    pub(crate) unwritten: Vec<String>,
}

fn unwritten_anywhere(root: &Path, here: &Tree) -> Vec<String> {
    let main = main_of(root);
    let mut trees: BTreeMap<PathBuf, Tree> = BTreeMap::new();
    let mut out = BTreeSet::new();
    for cell in crate::verbs::cells::list_cells(&main, None, Some("capped")).unwrap_or_default() {
        let one = std::slice::from_ref(&cell);
        if unwritten(&here.pages, one).is_empty() {
            continue;
        }
        let granted = cell["feature"].as_str().and_then(|feature| crate::verbs::status_full::find_granted_worktree_for_feature(&main, feature));
        let at = granted.map_or_else(|| root.to_path_buf(), |(_, path)| PathBuf::from(path));
        let tree = trees.entry(at.clone()).or_insert_with(|| apply::read(&at));
        out.extend(open_in(&at, &tree.pages, one).into_iter().map(|(id, _)| id));
    }
    out.into_iter().collect()
}

fn old_pages(tree: &Tree) -> impl Iterator<Item = &String> {
    tree.pages.iter().filter(|(_, page)| matches!(page.body, Body::NoData)).map(|(name, _)| name)
}

fn open_quality(tree: &Tree) -> Vec<MapGap> {
    let mut out: Vec<MapGap> = super::upkeep::quality(&tree.pages)
        .into_iter()
        .map(|gap| MapGap { feature: gap.feature.unwrap_or_default(), behavior: gap.behavior, detail: gap.detail, note: Note::Plain })
        .collect();
    out.extend(tree.pages.iter().filter_map(|(name, page)| {
        let detail = match &page.body {
            Body::Invalid(why) => format!("the page cannot be read: {why}"),
            Body::NoData | Body::Block(_) => return None,
        };
        Some(MapGap { feature: name.clone(), behavior: None, detail, note: Note::Plain })
    }));
    out
}

fn quality(tree: &Tree) -> Vec<MapGap> {
    let old = old_pages(tree).map(|name| MapGap { feature: name.clone(), behavior: None, detail: "the page has no bee-map block".to_string(), note: Note::Plain });
    open_quality(tree).into_iter().chain(old).collect()
}

fn cost_advice(tree: &Tree) -> Vec<MapGap> {
    blocks_of(&tree.pages)
        .flat_map(|(name, block)| block.behaviors.iter().filter(|b| !state::deprecated(b)).map(move |b| (name, b)))
        .flat_map(|(name, behavior)| {
            behavior.checks.iter().filter(|check| check.cost.is_none()).map(move |check| {
                let detail = format!("check {} has no cost, so quick leaves it out until it has \"cost\":{{\"secs\":<n>,\"starts\":[]}}", check.id);
                MapGap { feature: name.clone(), behavior: Some(behavior.id.to_string()), detail, note: Note::NoCost }
            })
        })
        .collect()
}

pub(crate) fn overview(root: &Path) -> Overview {
    let tree = apply::read(root);
    let (baseline, behaviors) = state::states(root, &main_of(root), &tree.pages, &tree.files, None);
    let stale: Vec<String> = behaviors.iter().filter(|b| b.state == State::Stale).map(|b| format!("{}/{}", b.feature, b.behavior)).collect();
    let open_gaps = open_quality(&tree).len();
    let indexed = root.join(apply::index_path()).is_file();
    let unwritten = unwritten_anywhere(root, &tree);
    let next = match unwritten.first() {
        Some(cell) => repair_command(cell),
        None if !indexed || open_gaps > 0 || !stale.is_empty() => "bee verify map".to_string(),
        None => "bee verify impact".to_string(),
    };
    Overview { pages: tree.pages.len(), open_gaps, stale, baseline, behaviors, next, unwritten }
}

#[derive(Debug, Default)]
struct Options {
    cell: Option<String>,
    files: Option<Vec<String>>,
    proposal: Option<String>,
    base: Option<String>,
    apply: bool,
    json: bool,
}

fn parse_args(words: &[&str]) -> Option<Options> {
    let mut out = Options::default();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let slot = match *word {
            "--json" => {
                out.json = true;
                continue;
            }
            "--apply" => {
                out.apply = true;
                continue;
            }
            "--cell" => &mut out.cell,
            "--proposal" => &mut out.proposal,
            "--base" => &mut out.base,
            "--files" => {
                let value = words.next().filter(|v| !v.trim().is_empty())?;
                out.files = Some(value.split(',').map(|f| f.trim().trim_start_matches("./").to_string()).filter(|f| !f.is_empty()).collect());
                continue;
            }
            _ => return None,
        };
        *slot = Some(words.next().filter(|v| !v.trim().is_empty())?.to_string());
    }
    Some(out)
}

#[derive(Debug, Serialize)]
struct Spent {
    ms: u64,
    files_read: usize,
    llm_calls: u64,
    environments: u64,
}

#[derive(Debug, Serialize)]
struct Report {
    schema: &'static str,
    event: &'static str,
    project: String,
    write: WriteMode,
    baseline: Baseline,
    actions: Vec<Action>,
    behaviors: Vec<BehaviorState>,
    areas: Vec<Area>,
    gaps: Vec<MapGap>,
    files_written: Vec<String>,
    cost: Spent,
    limits: Vec<String>,
    next: Vec<String>,
    #[serde(skip)]
    others: Option<String>,
    #[serde(skip)]
    pages: Option<BTreeSet<String>>,
}

struct Failure {
    kind: &'static str,
    message: String,
}

fn failure(kind: &'static str) -> impl Fn(String) -> Failure {
    move |message| Failure { kind, message }
}

struct Input {
    cell: Option<(Value, draft::CellFacts)>,
    proposal: Option<Proposal>,
}

fn input(options: &Options, root: &Path, main: &Path) -> Result<Input, Failure> {
    let cell = match &options.cell {
        None => None,
        Some(id) => {
            let found = crate::verbs::cells::read_cell(main, id).ok().flatten().ok_or_else(|| failure("usage")(format!("no cell {id}")))?;
            let facts = draft::facts(&found).map_err(failure("invalid_proposal"))?;
            Some((found, facts))
        }
    };
    let proposal = match &options.proposal {
        None => None,
        Some(path) => {
            let at = std::env::current_dir().map_or_else(|_| root.join(path), |cwd| cwd.join(path));
            let text = std::fs::read_to_string(at).map_err(|e| failure("usage")(format!("cannot read {path}: {e}")))?;
            let value: Value = serde_json::from_str(&text).map_err(|e| failure("invalid_proposal")(proposal::refused(&format!("the file is not JSON: {e}"))))?;
            let proposal = proposal::parse(&value).map_err(failure("invalid_proposal"))?;
            if let Some(why) = outside_entry(root, &proposal) {
                return Err(failure("invalid_proposal")(why));
            }
            if cell.is_none() && proposal.feature.is_none() {
                return Err(failure("invalid_proposal")(proposal::refused("feature: the proposal names no feature, and no --cell gives one; add \"feature\": \"<name>\"")));
            }
            Some(proposal)
        }
    };
    Ok(Input { cell, proposal })
}

fn unnamed(found: Vec<MapGap>, planned: &[MapGap]) -> Vec<MapGap> {
    const NO_VALUES: &str = "the behavior has no ";
    found
        .into_iter()
        .filter_map(|mut gap| {
            let Some(list) = gap.detail.strip_prefix(NO_VALUES) else { return Some(gap) };
            let said: BTreeSet<&str> = planned
                .iter()
                .filter(|other| other.feature == gap.feature && other.behavior == gap.behavior)
                .flat_map(|other| match &other.note {
                    Note::Missing(fields) | Note::Waits { fields, .. } => fields.as_slice(),
                    Note::Plain | Note::DeadCheck | Note::NoCost => &[],
                })
                .map(String::as_str)
                .collect();
            let left: Vec<&str> = list.split(", ").filter(|field| !said.contains(field)).collect();
            if left.is_empty() {
                return None;
            }
            gap.detail = format!("{NO_VALUES}{}", left.join(", "));
            Some(gap)
        })
        .collect()
}

fn whole_points(root: &Path, main: &Path, tree: &Tree) -> Vec<String> {
    let covered = decided::logged(main, root);
    let moved = apply::moved(root, tree);
    let refused = |command: &str| outward_in(root, tree, command);
    let plan = apply::plan(root, tree, &Scope { parts: &[], covered: &covered, outward: &refused, skill: true, index: true, moved: &moved, follow: true });
    let (_, behaviors) = state::states(root, main, &tree.pages, &tree.files, None);
    plan.actions
        .into_iter()
        .map(|a| a.feature)
        .chain(behaviors.into_iter().filter(|b| b.state == State::Stale).map(|b| b.feature))
        .chain(quality(tree).into_iter().map(|g| g.feature))
        .collect()
}

fn quoted(value: &str) -> String {
    if value.chars().all(|c| c.is_alphanumeric() || "-_./,:@~^+=".contains(c)) {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

fn again(options: &Options) -> String {
    let files = options.files.as_ref().map(|files| files.join(","));
    let given = [("--cell", &options.cell), ("--files", &files), ("--proposal", &options.proposal), ("--base", &options.base)];
    let same: String = given.iter().filter_map(|(flag, value)| value.as_deref().map(|v| format!(" {flag} {}", quoted(v)))).collect();
    format!("bee verify map{same} --apply")
}

fn command(options: &Options, root: &Path, main: &Path) -> Result<(Report, u8), Failure> {
    let start = Instant::now();
    let mode = write_mode(root).map_err(failure("invalid_config"))?;
    let Input { cell, proposal } = input(options, root, main)?;
    let based = options.base.as_deref().and_then(|base| crate::verbs::test_impact::changed_files(root, base, false).ok());
    if options.base.is_some() && based.is_none() {
        return Err(failure("usage")("the base cannot be read".to_string()));
    }
    let given = options.files.clone().or_else(|| based.map(|change| change.files));
    let unapproved = cell.as_ref().filter(|(_, facts)| !facts.approved).map(|(_, facts)| facts.cell.id.clone());
    let apply_it = options.apply && unapproved.is_none();
    let parts = |tree: &Tree| {
        let mut parts = Vec::new();
        let mut page = None;
        if let Some((_, facts)) = &cell {
            let files = given.clone().unwrap_or_else(|| facts.files.clone());
            let drafted = draft_in(root, tree, facts, &files);
            page = drafted.as_ref().map(|d| d.page.clone());
            parts.extend(drafted.as_ref().map(cell_part));
        }
        if let Some(proposal) = proposal.clone() {
            parts.push(report_part(proposal, page.as_deref())?);
        }
        Ok(parts)
    };
    let repairs = cell.is_none() && proposal.is_none();
    let request = Run { root, apply: apply_it, skill: true, repair: true, moves: repairs, index: true };
    let Ran { mut plan, written, pages } = run(&request, &parts, &BTreeSet::new()).map_err(failure("write_failed"))?;
    let tree = apply::read(root);
    let (baseline, behaviors) = state::states(root, main, &tree.pages, &tree.files, options.base.as_deref());
    for stale in behaviors.iter().filter(|b| b.state == State::Stale) {
        plan.actions.push(Action::new(Act::MarkStale, &stale.feature, Some(&stale.behavior), stale.reasons.join("; ")));
    }
    if let Some(id) = unapproved.filter(|_| options.apply) {
        plan.actions.push(Action::new(Act::Blocked, "", None, format!("cell {id} is not approved, so nothing is written")));
    }
    let mut gaps = plan.gaps;
    let found = unnamed(quality(&tree), &gaps);
    gaps.extend(found);
    gaps.extend(cost_advice(&tree));
    let scope = (!repairs).then_some(pages);
    let in_scope = |feature: &str| scope.as_ref().is_none_or(|pages| feature.is_empty() || feature == apply::SKILL_NAME || pages.contains(feature));
    let other = scope.as_ref().map_or(0, |_| {
        let whole = whole_points(root, main, &tree);
        whole.iter().filter(|feature| !in_scope(feature)).count()
    });
    plan.actions.retain(|a| in_scope(&a.feature));
    gaps.retain(|g| in_scope(&g.feature));
    let blocks: Vec<&map::Block> = tree.pages.values().filter_map(|p| if let Body::Block(b) = &p.body { Some(b) } else { None }).collect();
    let survey = survey::survey(root, &tree.files);
    let mut areas: Vec<Area> = survey
        .areas
        .into_iter()
        .filter(|area| {
            let inside = |file: &str| area.path == "." || file.strip_prefix(area.path.as_str()).is_some_and(|rest| rest.starts_with('/'));
            !tree.files.iter().any(|file| inside(file) && blocks.iter().any(|block| draft::matched(block, file)))
        })
        .collect();
    areas.extend(
        given
            .iter()
            .flatten()
            .filter(|file| crate::verbs::test_impact::is_code_path(file) && !blocks.iter().any(|block| draft::matched(block, file)))
            .map(|file| Area { path: file.clone(), why: "no page matches the file".to_string() }),
    );
    let mut limits: Vec<String> = LIMITS.iter().map(|l| l.to_string()).collect();
    limits.extend(written.limits);
    if let Some(why) = &written.failed {
        limits.push(format!("write_failed: {why}"));
    }
    if survey.left_out > 0 {
        limits.push(format!("{} areas were left out", survey.left_out));
    }
    let others = (other > 0).then(|| format!("{other} other open points: `bee verify map` with no proposal shows them"));
    limits.extend(others.clone());
    let at = |feature: &str, behavior: Option<&str>| behavior.map_or_else(|| feature.to_string(), |b| format!("{feature}/{b}"));
    let asked = plan.actions.iter().filter(|a| a.action == Act::NeedsDecision).filter_map(|a| {
        Some((a.token.as_deref()?, at(&a.feature, a.behavior.as_deref()), a.fields.join(", ")))
    });
    let held = gaps.iter().filter_map(|g| match &g.note {
        Note::Waits { token, fields } => Some((token.as_deref()?, at(&g.feature, g.behavior.as_deref()), fields.join(", "))),
        Note::Plain | Note::DeadCheck | Note::NoCost | Note::Missing(_) => None,
    });
    let mut seen = BTreeSet::new();
    let mut next: Vec<String> = asked
        .chain(held)
        .filter(|(token, _, _)| seen.insert(*token))
        .map(|(token, at, fields)| format!("different: {at}: {fields}; token {token}"))
        .collect();
    if !next.is_empty() {
        next.push(super::OWNER_ANSWER.to_string());
        next.push(super::OPEN_END.to_string());
    }
    let waiting = plan.actions.iter().any(|a| !a.written && matches!(a.action, Act::Create | Act::Update | Act::Deprecate));
    if waiting && !options.apply {
        next.push(again(options));
    }
    let exit = if written.failed.is_some() {
        EXIT_FAILED_WRITE
    } else if plan.actions.iter().any(|a| matches!(a.action, Act::NeedsDecision | Act::Blocked)) {
        EXIT_OPEN
    } else {
        0
    };
    let report = Report {
        schema: SCHEMA,
        event: if options.apply { "apply" } else { "preview" },
        project: root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        write: mode,
        baseline,
        actions: plan.actions,
        behaviors,
        areas,
        gaps,
        files_written: written.saved.into_iter().map(|s| s.path).collect(),
        cost: Spent { ms: u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX), files_read: tree.texts.len() + survey.files_read, llm_calls: 0, environments: 0 },
        limits,
        next,
        others,
        pages: scope,
    };
    Ok((report, exit))
}

fn text(report: &Report) -> String {
    let mut lines = vec![format!("feature map {}: write {}", report.event, if report.write == WriteMode::Auto { "auto" } else { "off" })];
    for action in &report.actions {
        let word = serde_json::to_value(action.action).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let at = match &action.behavior {
            Some(behavior) => format!("{}/{behavior}", action.feature),
            None => action.feature.clone(),
        };
        let done = if action.written { "  written" } else { "" };
        lines.push(format!("  {word} {at}: {}{done}", action.why));
        if let Some(token) = action.token.as_ref().filter(|_| action.action == Act::NeedsDecision) {
            lines.push(format!("    from: {}\n    to: {}\n    token: {token}", action.from, action.to));
        }
    }
    for behavior in report.behaviors.iter().filter(|b| report.pages.as_ref().is_none_or(|pages| pages.contains(&b.feature))) {
        let state = serde_json::to_value(behavior.state).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        lines.push(format!("{}/{}: {state}", behavior.feature, behavior.behavior));
    }
    lines.extend(report.gaps.iter().map(|g| format!("gap {}{}: {}", g.feature, g.behavior.as_ref().map_or_else(String::new, |b| format!("/{b}")), g.detail)));
    lines.extend(report.files_written.iter().map(|f| format!("wrote {f}")));
    lines.extend(report.others.iter().cloned());
    lines.extend(report.next.iter().map(|n| format!("next: {n}")));
    lines.join("\n")
}

fn refuse(failure: &Failure, json: bool) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify_pretty(&json!({"schema": SCHEMA, "error": failure.message, "kind": failure.kind})));
    } else {
        eprintln!("bee verify map: {}", failure.message);
    }
    ExitCode::from(if failure.kind == "write_failed" { EXIT_FAILED_WRITE } else { super::EXIT_USAGE })
}

pub(super) fn try_native(words: &[&str]) -> ExitCode {
    let json = words.contains(&"--json");
    let Some(options) = parse_args(words) else {
        return refuse(&failure("usage")("wrong or missing flags; see bee verify map --help".to_string()), json);
    };
    let Some(RootsWt::Go(roots)) = std::env::current_dir().ok().map(|cwd| resolve_store_root_worktree(&cwd)) else {
        return refuse(&failure("usage")("no bee store here: run it inside a project with a .bee directory".to_string()), json);
    };
    let done = command(&options, &roots.work_root, &roots.main_root()).and_then(|(report, exit)| {
        let value = serde_json::to_value(&report).map_err(|e| failure("usage")(e.to_string()))?;
        println!("{}", if options.json { jsjson::stringify_pretty(&value) } else { text(&report) });
        Ok(ExitCode::from(exit))
    });
    done.unwrap_or_else(|why| refuse(&why, json))
}
