use super::lifecycle::symbols::SymbolName;
use crate::verbs::verdict::{page_items, Glob};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::ops::Range;

const FENCE_INFO: &str = "json bee-map";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Method {
    Command,
    Request,
    Ui,
    Contract,
    Static,
    E2e,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Start {
    Install,
    Clone,
    Build,
    Stack,
    Worker,
    E2e,
    FullSuite,
    Network,
}

impl Start {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Start::Install => "install",
            Start::Clone => "clone",
            Start::Build => "build",
            Start::Stack => "stack",
            Start::Worker => "worker",
            Start::E2e => "e2e",
            Start::FullSuite => "full_suite",
            Start::Network => "network",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CheckStage {
    #[default]
    Affected,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Risk {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expect {
    Exit(i64),
    Json { pointer: String, equals: Value },
    Contains(String),
    Absent(String),
    SameAs(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cost {
    pub(crate) secs: u64,
    pub(crate) starts: BTreeSet<Start>,
}

#[derive(Debug, Clone)]
pub(crate) struct Pattern {
    pub(crate) text: String,
    glob: Glob,
}

impl Pattern {
    pub(crate) fn matches(&self, path: &str) -> bool {
        self.glob.matches(path)
    }
}

pub(crate) fn any_match(patterns: &[Pattern], path: &str) -> bool {
    patterns.iter().any(|p| p.matches(path))
}

#[derive(Debug, Clone)]
pub(crate) struct Check {
    pub(crate) id: String,
    pub(crate) method: Method,
    pub(crate) run: String,
    pub(crate) expect: Vec<Expect>,
    pub(crate) observe: Option<String>,
    pub(crate) cost: Option<Cost>,
    pub(crate) timeout_secs: Option<u64>,
    pub(crate) ready: Option<String>,
    pub(crate) stage: CheckStage,
}

impl Check {
    fn expected_exit(&self) -> Vec<i64> {
        let exits: Vec<i64> = self.expect.iter().filter_map(|e| if let Expect::Exit(n) = e { Some(*n) } else { None }).collect();
        if exits.is_empty() {
            vec![0]
        } else {
            exits
        }
    }

    pub(crate) fn keeps(&self, base: &Check) -> bool {
        self.run == base.run
            && self.ready == base.ready
            && base.expect.iter().all(|e| !matches!(e, Expect::SameAs(_)) || self.expect.contains(e))
            && self.keeps_moved(base)
    }

    pub(crate) fn keeps_moved(&self, base: &Check) -> bool {
        let files = |check: &Check| check.expect.iter().filter(|e| matches!(e, Expect::SameAs(_))).count();
        self.method == base.method
            && self.stage == base.stage
            && self.ready.is_some() == base.ready.is_some()
            && self.timeout_secs == base.timeout_secs
            && self.cost == base.cost
            && self.expected_exit() == base.expected_exit()
            && files(self) >= files(base)
            && base.expect.iter().all(|e| matches!(e, Expect::Exit(_) | Expect::SameAs(_)) || self.expect.contains(e))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct E2eRule {
    pub(crate) when: Option<Vec<Pattern>>,
}

pub(crate) const ENTRY_LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    pub(crate) file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) symbol: Option<String>,
}

impl Entry {
    pub(crate) fn label(&self) -> String {
        match &self.symbol {
            Some(symbol) => format!("{}#{symbol}", self.file),
            None => self.file.clone(),
        }
    }

    pub(crate) fn same(&self, other: &Entry) -> bool {
        let names = |entry: &Entry| entry.symbol.as_deref().and_then(SymbolName::parse);
        self.file == other.file && names(self) == names(other)
    }
}

pub(crate) fn entry_shape(entries: &[Entry]) -> Result<(), String> {
    if entries.len() > ENTRY_LIMIT {
        return Err(format!("entry_points holds at most {ENTRY_LIMIT} items"));
    }
    for entry in entries {
        let dotted = entry.file.split('/').any(|part| part == "." || part.is_empty()) && !entry.file.starts_with('/');
        if entry.file.trim().is_empty() || entry.file.contains(['*', '#']) || dotted {
            return Err(format!("entry_points file \"{}\" must be one path of a file, with no glob and no `#`", entry.file));
        }
        if entry.symbol.as_deref().is_some_and(|symbol| SymbolName::parse(symbol).is_none()) {
            return Err(format!("entry_points symbol \"{}\" is no name", entry.symbol.as_deref().unwrap_or_default()));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct Behavior {
    pub(crate) id: String,
    pub(crate) line: Option<String>,
    pub(crate) criteria: Vec<String>,
    pub(crate) result: Option<String>,
    pub(crate) risk: Option<Risk>,
    pub(crate) paths: Vec<Pattern>,
    pub(crate) e2e: Option<E2eRule>,
    pub(crate) observe: Option<String>,
    pub(crate) checks: Vec<Check>,
    pub(crate) incomplete: Vec<(String, &'static str)>,
    pub(crate) held: Vec<(String, Vec<Expect>)>,
    pub(crate) entry_points: Vec<Entry>,
}

pub(crate) fn entry_points(behavior: &Behavior) -> &[Entry] {
    &behavior.entry_points
}

#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub(crate) paths: Vec<Pattern>,
    pub(crate) depends_on: Vec<Pattern>,
    pub(crate) behaviors: Vec<Behavior>,
}

impl Block {
    pub(crate) fn touched_by(&self, behavior: &Behavior, path: &str) -> bool {
        any_match(self.paths_of(behavior), path) || behavior.entry_points.iter().any(|entry| entry.file == path)
    }

    pub(crate) fn paths_of<'a>(&'a self, behavior: &'a Behavior) -> &'a [Pattern] {
        if behavior.paths.is_empty() {
            &self.paths
        } else {
            &behavior.paths
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Body {
    NoData,
    Invalid(String),
    Block(Block),
}

#[derive(Debug, Clone)]
pub(crate) struct Page {
    pub(crate) entries: Vec<String>,
    pub(crate) body: Body,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBlock {
    paths: Option<Vec<String>>,
    depends_on: Option<Vec<String>>,
    behaviors: Option<Vec<RawBehavior>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBehavior {
    id: String,
    line: Option<String>,
    criteria: Option<Vec<String>>,
    result: Option<String>,
    risk: Option<Risk>,
    paths: Option<Vec<String>>,
    e2e: Option<RawE2e>,
    observe: Option<String>,
    checks: Option<Vec<RawCheck>>,
    entry_points: Option<Vec<Entry>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawE2e {
    when: Option<Vec<String>>,
    #[serde(rename = "why")]
    _why: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCheck {
    id: Option<String>,
    method: Option<Method>,
    run: Option<String>,
    expect: Option<Vec<Value>>,
    observe: Option<String>,
    cost: Option<RawCost>,
    timeout_secs: Option<u64>,
    ready: Option<String>,
    #[serde(rename = "reset")]
    _reset: Option<String>,
    stage: Option<CheckStage>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawCost {
    secs: Option<u64>,
    starts: Option<BTreeSet<Start>>,
}

impl RawCost {
    pub(crate) fn known(self) -> Option<Cost> {
        Some(Cost { secs: self.secs?, starts: self.starts? })
    }
}

pub(crate) fn patterns(texts: Option<Vec<String>>) -> Result<Vec<Pattern>, String> {
    texts
        .unwrap_or_default()
        .into_iter()
        .map(|text| match Glob::parse(text.trim()) {
            Some(glob) => Ok(Pattern { text: text.trim().to_string(), glob }),
            None => Err(format!("path \"{text}\" must be a glob inside the project")),
        })
        .collect()
}

fn inside(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|part| part == "..")
}

fn expect_item(raw: &Value) -> Result<Expect, String> {
    let wrong = || format!("expect item {raw} is not one of exit, json with equals, contains, absent, same_as");
    let map: &Map<String, Value> = raw.as_object().ok_or_else(wrong)?;
    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
    let text = |key: &str| map[key].as_str().map(str::to_string).filter(|s| !s.is_empty()).ok_or_else(wrong);
    match keys.as_slice() {
        ["exit"] => map["exit"].as_i64().map(Expect::Exit).ok_or_else(wrong),
        ["contains"] => text("contains").map(Expect::Contains),
        ["absent"] => text("absent").map(Expect::Absent),
        ["same_as"] => text("same_as").ok().filter(|p| inside(p)).map(Expect::SameAs).ok_or_else(wrong),
        [_, _] if map.contains_key("json") && map.contains_key("equals") => {
            let pointer = map["json"].as_str().filter(|p| p.is_empty() || p.starts_with('/')).ok_or_else(wrong)?;
            Ok(Expect::Json { pointer: pointer.to_string(), equals: map["equals"].clone() })
        }
        _ => Err(wrong()),
    }
}

pub(crate) fn expects(raw: Option<Vec<Value>>) -> Result<Vec<Expect>, String> {
    raw.unwrap_or_default().iter().map(expect_item).collect()
}

fn filled(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

fn behavior(raw: RawBehavior) -> Result<Behavior, String> {
    let id = filled(Some(raw.id)).ok_or("a behavior has an empty id")?;
    let at = |why: String| format!("behavior {id}: {why}");
    let mut checks = Vec::new();
    let mut incomplete = Vec::new();
    let mut held = Vec::new();
    let mut ids = BTreeSet::new();
    for (index, check) in raw.checks.unwrap_or_default().into_iter().enumerate() {
        let check_id = filled(check.id).unwrap_or_else(|| (index + 1).to_string());
        if check_id.contains('@') || !ids.insert(check_id.clone()) {
            return Err(at(format!("check id \"{check_id}\" is double or holds `@`")));
        }
        let expect = expects(check.expect).map_err(at)?;
        match (check.method, filled(check.run)) {
            (Some(method), Some(run)) => checks.push(Check {
                id: check_id,
                method,
                run,
                expect,
                observe: filled(check.observe),
                cost: check.cost.and_then(RawCost::known),
                timeout_secs: check.timeout_secs,
                ready: filled(check.ready),
                stage: check.stage.unwrap_or_default(),
            }),
            (method, _) => {
                held.push((check_id.clone(), expect));
                incomplete.push((check_id, if method.is_none() { "method" } else { "run" }));
            }
        }
    }
    let e2e = match raw.e2e {
        Some(rule) => Some(E2eRule { when: match rule.when { Some(when) => Some(patterns(Some(when)).map_err(at)?), None => None } }),
        None => None,
    };
    let entry_points = raw.entry_points.unwrap_or_default();
    entry_shape(&entry_points).map_err(at)?;
    Ok(Behavior {
        entry_points,
        line: filled(raw.line),
        criteria: raw.criteria.unwrap_or_default(),
        result: filled(raw.result),
        risk: raw.risk,
        paths: patterns(raw.paths).map_err(at)?,
        e2e,
        observe: filled(raw.observe),
        checks,
        incomplete,
        held,
        id,
    })
}

fn block(text: &str) -> Result<Block, String> {
    let raw: RawBlock = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let behaviors: Vec<Behavior> = raw.behaviors.unwrap_or_default().into_iter().map(behavior).collect::<Result<_, _>>()?;
    let mut ids = BTreeSet::new();
    if let Some(double) = behaviors.iter().find(|b| !ids.insert(b.id.as_str())) {
        return Err(format!("behavior id \"{}\" appears twice", double.id));
    }
    Ok(Block { paths: patterns(raw.paths)?, depends_on: patterns(raw.depends_on)?, behaviors })
}

pub(crate) fn fence_spans(page: &str) -> Result<Vec<Range<usize>>, String> {
    let mut blocks = Vec::new();
    let mut open: Option<(usize, Option<usize>)> = None;
    let mut next = 0;
    for line in page.split_inclusive('\n') {
        let start = next;
        next += line.len();
        let trimmed = line.trim_start();
        let ticks = trimmed.len() - trimmed.trim_start_matches('`').len();
        match open {
            None if ticks >= 3 => {
                let ours = trimmed[ticks..].trim() == FENCE_INFO;
                open = Some((ticks, ours.then_some(next)));
            }
            Some((width, body)) if ticks >= width && trimmed[ticks..].trim().is_empty() => {
                blocks.extend(body.map(|from| from..start));
                open = None;
            }
            _ => {}
        }
    }
    match open {
        Some((_, Some(_))) => Err(format!("the `{FENCE_INFO}` fence is not closed")),
        _ => Ok(blocks),
    }
}

pub(crate) fn parse(text: &str) -> Page {
    let body = match fence_spans(text) {
        Err(why) => Body::Invalid(why),
        Ok(blocks) => match blocks.as_slice() {
            [] => Body::NoData,
            [one] => block(&text[one.clone()]).map_or_else(Body::Invalid, Body::Block),
            _ => Body::Invalid(format!("a page has at most one `{FENCE_INFO}` fence")),
        },
    };
    Page { entries: page_items(text), body }
}
