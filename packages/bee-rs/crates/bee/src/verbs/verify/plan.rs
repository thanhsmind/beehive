use super::config::{Config, Required, Stage};
use super::cost::Sign;
use super::decided::{deprecated, retires, Token};
use super::lifecycle::symbols::Follow;
use super::map::{any_match, entry_points, Behavior, Block, Body, Check, CheckStage, Cost, Entry, Expect, Method, Page, Pattern, Risk, Start};
use super::packages::{join, Graph};
use crate::verbs::test_impact::is_code_path;
use serde::ser::{SerializeMap, Serializer};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Pages = BTreeMap<String, Page>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GapKind {
    MapMissing,
    PageInvalid,
    NoData,
    StalePath,
    Unmapped,
    NoCheck,
    NoCost,
    NoE2eCheck,
    MapWeakened,
    RequestMissing,
    EntryUnresolved,
    ReferenceCoverage,
}

impl GapKind {
    pub(crate) fn word(self) -> &'static str {
        match self {
            GapKind::MapMissing => "map_missing",
            GapKind::PageInvalid => "page_invalid",
            GapKind::NoData => "no_data",
            GapKind::StalePath => "stale_path",
            GapKind::Unmapped => "unmapped",
            GapKind::NoCheck => "no_check",
            GapKind::NoCost => "no_cost",
            GapKind::NoE2eCheck => "no_e2e_check",
            GapKind::MapWeakened => "map_weakened",
            GapKind::RequestMissing => "request_missing",
            GapKind::EntryUnresolved => "entry_unresolved",
            GapKind::ReferenceCoverage => "reference_coverage",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Gap {
    pub(crate) kind: GapKind,
    pub(crate) feature: Option<String>,
    pub(crate) behavior: Option<String>,
    pub(crate) file: Option<String>,
    pub(crate) detail: String,
    pub(crate) open: bool,
}

impl Gap {
    pub(crate) fn new(kind: GapKind, feature: Option<&str>, behavior: Option<&str>, detail: String) -> Gap {
        let open = match kind {
            GapKind::NoData | GapKind::NoCost | GapKind::ReferenceCoverage => false,
            GapKind::MapMissing | GapKind::PageInvalid | GapKind::StalePath | GapKind::Unmapped | GapKind::NoCheck | GapKind::NoE2eCheck | GapKind::MapWeakened | GapKind::RequestMissing | GapKind::EntryUnresolved => true,
        };
        Gap { kind, feature: feature.map(str::to_string), behavior: behavior.map(str::to_string), file: None, detail, open }
    }

    pub(crate) fn on(mut self, file: &str) -> Gap {
        self.file = Some(file.to_string());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Defer {
    NeedsE2e,
    E2eNotNeeded,
    CostUnknown,
    CostHigh,
    CostContradicted,
    OverBudget,
    NotReady,
    FullOnly,
}

impl Defer {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Defer::NeedsE2e => "needs_e2e",
            Defer::E2eNotNeeded => "e2e_not_needed",
            Defer::CostUnknown => "cost_unknown",
            Defer::CostHigh => "cost_high",
            Defer::CostContradicted => "cost_contradicted",
            Defer::OverBudget => "over_budget",
            Defer::NotReady => "not_ready",
            Defer::FullOnly => "full_only",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    Exit,
    Json,
    Contains,
    Absent,
    SameAs,
    ResultLine,
    CaseFailed,
}

impl Fault {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Fault::Exit => "expected_exit",
            Fault::Json => "expected_json",
            Fault::Contains => "expected_text",
            Fault::Absent => "unwanted_text",
            Fault::SameAs => "output_changed",
            Fault::ResultLine => "result_line_fail",
            Fault::CaseFailed => "verdict_case_failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doubt {
    NoExpectation,
    NoEvidence,
    ZeroTests,
    Skipped,
    ResetFailed,
    ExpectedFileUnreadable,
}

impl Doubt {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Doubt::NoExpectation => "no_expectation",
            Doubt::NoEvidence => "pass_line_without_evidence",
            Doubt::ZeroTests => "zero_tests",
            Doubt::Skipped => "result_line_skip",
            Doubt::ResetFailed => "reset_failed",
            Doubt::ExpectedFileUnreadable => "expected_file_unreadable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gone {
    NotRun,
    Timeout,
    Cancelled,
    Signal,
    StartError,
    ProgramMissing,
    LimitHit,
    CostExceeded,
    NotReady,
    CandidateChanged,
    DirtyCandidate,
    FullSuiteNotRequested,
    NoDriver,
    CaseNotPassed,
    RunRefused,
}

impl Gone {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Gone::NotRun => "not_run",
            Gone::Timeout => "timeout",
            Gone::Cancelled => "cancelled",
            Gone::Signal => "signal",
            Gone::StartError => "start_error",
            Gone::ProgramMissing => "program_missing",
            Gone::LimitHit => "limit_reached",
            Gone::CostExceeded => "cost_exceeded",
            Gone::NotReady => "not_ready",
            Gone::CandidateChanged => "candidate_changed",
            Gone::DirtyCandidate => "dirty_candidate",
            Gone::FullSuiteNotRequested => "full_suite_not_requested",
            Gone::NoDriver => "no_driver",
            Gone::CaseNotPassed => "verdict_case_not_passed",
            Gone::RunRefused => "run_refused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum State {
    Planned,
    Passed,
    Failed(Fault),
    Unjudged(Doubt),
    Missing(Gone),
    Deferred(Defer),
}

impl State {
    pub(crate) fn words(&self) -> (&'static str, Option<&'static str>) {
        match self {
            State::Planned => ("planned", None),
            State::Passed => ("passed", None),
            State::Failed(why) => ("failed", Some(why.word())),
            State::Unjudged(why) => ("unjudged", Some(why.word())),
            State::Missing(why) => ("missing", Some(why.word())),
            State::Deferred(why) => ("deferred", Some(why.word())),
        }
    }
}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (state, reason) = self.words();
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("state", state)?;
        map.serialize_entry("reason", &reason)?;
        map.end()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Hit {
    Direct,
    Dependency,
    Consumer,
    Full,
    Required,
    Reference,
}

impl Hit {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Hit::Direct => "direct",
            Hit::Dependency => "dependency",
            Hit::Consumer => "consumer",
            Hit::Full => "full",
            Hit::Required => "required",
            Hit::Reference => "reference",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Why {
    pub(crate) hit: Hit,
    pub(crate) file: Option<String>,
    pub(crate) packages: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reference: Option<Reference>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Reference {
    pub(crate) source: String,
    pub(crate) location: String,
    pub(crate) coverage: String,
}

impl Why {
    pub(crate) fn text(&self) -> String {
        if let Some(found) = &self.reference {
            return format!("{} by {} of {}, coverage {}", self.hit.word(), found.location, found.source, found.coverage);
        }
        let mut out = self.hit.word().to_string();
        if let Some(file) = &self.file {
            out.push_str(&format!(" by {file}"));
        }
        if !self.packages.is_empty() {
            out.push_str(&format!(" through {}", self.packages.join(" -> ")));
        }
        out
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ItemCost {
    pub(crate) secs: Option<u64>,
    pub(crate) starts: Option<BTreeSet<Start>>,
    pub(crate) basis: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Base,
    Candidate,
}

#[derive(Debug, Clone)]
pub(crate) struct Spec {
    pub(crate) expect: Vec<Expect>,
    pub(crate) timeout_secs: Option<u64>,
    pub(crate) ready: Option<String>,
    pub(crate) risk: Option<Risk>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Evidence {
    pub(crate) path: String,
    pub(crate) sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Item {
    pub(crate) feature: Option<String>,
    pub(crate) behavior: String,
    pub(crate) entry: Option<String>,
    pub(crate) criteria: Vec<String>,
    pub(crate) check: String,
    pub(crate) method: Option<Method>,
    pub(crate) run: String,
    pub(crate) observe: Option<String>,
    pub(crate) why: Why,
    pub(crate) cost: ItemCost,
    #[serde(flatten)]
    pub(crate) state: State,
    pub(crate) actual_ms: Option<u64>,
    pub(crate) exit: Option<i64>,
    pub(crate) evidence: Vec<Evidence>,
    pub(crate) reused_from: Option<String>,
    #[serde(skip)]
    pub(crate) spec: Spec,
}

impl Item {
    pub(crate) fn name(&self) -> String {
        match &self.feature {
            Some(feature) => format!("{feature}/{}/{}", self.behavior, self.check),
            None => format!("required/{}", self.check),
        }
    }
}

pub(crate) struct Input<'a> {
    pub(crate) stage: Stage,
    pub(crate) changed: &'a [String],
    pub(crate) base: &'a Pages,
    pub(crate) candidate: &'a Pages,
    pub(crate) graph: &'a Graph,
    pub(crate) candidate_files: &'a BTreeSet<String>,
    pub(crate) base_files: &'a BTreeSet<String>,
    pub(crate) renames: &'a BTreeMap<String, String>,
    pub(crate) config: &'a Config,
    pub(crate) base_required: &'a [Required],
    pub(crate) accepted: bool,
    pub(crate) named: &'a BTreeSet<String>,
    pub(crate) outward: Option<&'a dyn Fn(&str) -> bool>,
    pub(crate) scan: &'a dyn Fn(&str) -> Vec<Sign>,
    pub(crate) content: &'a dyn Fn(Side, &str) -> Option<Vec<u8>>,
    pub(crate) follow: &'a dyn Fn(&Entry) -> Follow,
    pub(crate) within: &'a dyn Fn(&str) -> bool,
}

#[derive(Debug, Default)]
pub(crate) struct Plan {
    pub(crate) files: Vec<String>,
    pub(crate) planned: Vec<Item>,
    pub(crate) deferred: Vec<Item>,
    pub(crate) gaps: Vec<Gap>,
    pub(crate) ended: BTreeSet<(String, String)>,
    pub(crate) from_base: BTreeSet<(Option<String>, String, String)>,
}

pub(crate) const NO_CHECK: &str = "the behavior has no check";

fn counts(path: &str) -> bool {
    !path.starts_with(".bee/") || path.starts_with(".bee/verify/")
}

fn block(page: Option<&Page>) -> Option<&Block> {
    match page.map(|p| &p.body) {
        Some(Body::Block(block)) => Some(block),
        Some(Body::NoData | Body::Invalid(_)) | None => None,
    }
}

fn find<'a>(block: Option<&'a Block>, id: &str) -> Option<&'a Behavior> {
    block?.behaviors.iter().find(|b| b.id == id)
}

fn same_as(expect: &[Expect]) -> impl Iterator<Item = &str> {
    expect.iter().filter_map(|e| match e {
        Expect::SameAs(file) => Some(file.as_str()),
        Expect::Exit(_) | Expect::Json { .. } | Expect::Contains(_) | Expect::Absent(_) => None,
    })
}

fn texts(patterns: &[Pattern]) -> BTreeSet<&str> {
    patterns.iter().map(|p| p.text.as_str()).collect()
}

fn dropped<'a>(old: &'a [Pattern], new: &'a [Pattern]) -> impl Iterator<Item = &'a Pattern> {
    let kept = texts(new);
    old.iter().filter(move |p| !kept.contains(p.text.as_str()))
}

fn when_of(behavior: &Behavior) -> Option<&[Pattern]> {
    behavior.e2e.as_ref().and_then(|rule| rule.when.as_deref())
}

#[derive(Clone, Copy)]
struct Home<'a> {
    block: &'a Block,
    behavior: &'a Behavior,
}

fn home<'a>(page: Option<&'a Page>, id: &str) -> Option<Home<'a>> {
    let block = block(page)?;
    Some(Home { block, behavior: find(Some(block), id)? })
}

enum Closes {
    Approval,
    Decision(Token),
}

struct Loss {
    behavior: String,
    why: String,
    closes: Closes,
}

fn exits(expect: &[Expect]) -> Vec<i64> {
    let found: Vec<i64> = expect.iter().filter_map(|e| if let Expect::Exit(code) = e { Some(*code) } else { None }).collect();
    if found.is_empty() {
        vec![0]
    } else {
        found
    }
}

fn keeps_items(now: &[Expect], was: &[Expect]) -> bool {
    exits(now) == exits(was)
        && same_as(now).count() >= same_as(was).count()
        && was.iter().all(|e| matches!(e, Expect::Exit(_) | Expect::SameAs(_)) || now.contains(e))
}

pub(crate) fn only_adds(now: &[Expect], was: &[Expect]) -> bool {
    keeps_items(now, was) && was.iter().all(|e| now.contains(e))
}

fn expectations<'a>(behavior: &'a Behavior, id: &str) -> Option<&'a [Expect]> {
    let ran = behavior.checks.iter().filter(|c| c.id == id).map(|c| c.expect.as_slice());
    ran.chain(behavior.held.iter().filter(|(held, _)| held == id).map(|(_, expect)| expect.as_slice())).next()
}

fn when_texts(behavior: &Behavior) -> Option<Option<BTreeSet<&str>>> {
    behavior.e2e.as_ref().map(|rule| rule.when.as_deref().map(texts))
}

struct Seen<'a> {
    block: &'a Block,
    behavior: &'a Behavior,
    side: Side,
}

impl Input<'_> {
    fn matches_a_file(&self, patterns: &[Pattern], files: &BTreeSet<String>) -> bool {
        files.iter().any(|f| any_match(patterns, f))
    }

    fn retired(&self, block: &Block, behavior: &Behavior) -> bool {
        let paths = block.paths_of(behavior);
        !paths.is_empty() && !self.matches_a_file(paths, self.candidate_files)
    }

    fn rewritten<'a>(&self, changed: &[String], expect: &'a [Expect]) -> Vec<&'a str> {
        same_as(expect)
            .filter(|file| {
                let path = join("", file);
                self.base_files.contains(&path) && changed.contains(&path)
            })
            .collect()
    }

    fn live(&self, pattern: &Pattern) -> bool {
        self.matches_a_file(std::slice::from_ref(pattern), self.candidate_files)
    }

    fn holds_content(&self, check: &Check, base_file: &str) -> bool {
        let was = (self.content)(Side::Base, &join("", base_file));
        was.is_some() && same_as(&check.expect).any(|file| (self.content)(Side::Candidate, &join("", file)) == was)
    }

    fn files_of<'s>(&'s self, was: Home<'s>) -> impl Iterator<Item = &'s String> {
        let paths = was.block.paths_of(was.behavior);
        self.base_files.iter().filter(move |f| any_match(paths, f))
    }

    fn elsewhere(&self, was: Home) -> Vec<Home<'_>> {
        let id = &was.behavior.id;
        let others: Vec<Home> = self
            .candidate
            .iter()
            .filter(|(name, _)| home(self.base.get(*name), id).is_none())
            .filter_map(|(_, page)| home(Some(page), id))
            .collect();
        let now: Vec<&String> = self.files_of(was).filter_map(|f| self.renames.get(f).or_else(|| self.candidate_files.get(f))).collect();
        let fits = |h: &Home| !now.is_empty() && now.iter().all(|f| any_match(h.block.paths_of(h.behavior), f));
        let fitting: Vec<Home> = others.iter().copied().filter(fits).collect();
        if fitting.is_empty() {
            others
        } else {
            fitting
        }
    }

    fn holds(&self, seen: &Seen, path: &str) -> bool {
        seen.block.touched_by(seen.behavior, path) || entry_points(seen.behavior).iter().any(|entry| matches!((self.follow)(entry), Follow::Moved { file, .. } if file == path))
    }

    fn entry_dropped(&self, was: &Behavior, now: Home) -> bool {
        entry_points(was).iter().any(|entry| {
            let kept = |file: &str| now.block.touched_by(now.behavior, file);
            let followed = || matches!((self.follow)(entry), Follow::Moved { file, .. } if kept(&file));
            self.candidate_files.contains(&entry.file) && !kept(&entry.file) && !followed()
        })
    }

    fn narrowed(&self, old: &[Pattern], new: &[Pattern], moved: bool) -> bool {
        let gone: Vec<&Pattern> = dropped(old, new).collect();
        let strayed = || self.renames.iter().any(|(was, is)| any_match(old, was) && !any_match(new, is));
        gone.iter().any(|glob| self.live(glob)) || ((moved || !gone.is_empty()) && strayed())
    }

    fn hits(&self, changed: &[String], sides: &[Seen], drop_base: bool) -> Vec<Why> {
        let own: BTreeSet<&str> = self
            .candidate_files
            .union(self.base_files)
            .filter(|f| sides.iter().any(|s| s.block.touched_by(s.behavior, f)))
            .filter_map(|f| self.graph.package_of(f))
            .collect();
        let consumed = |file: &str| {
            let needed = self.graph.package_of(file)?;
            own.iter().filter(|p| **p != needed).find_map(|consumer| self.graph.chain(consumer, needed))
        };
        changed
            .iter()
            .filter_map(|file| {
                let stays = self.candidate_files.contains(file);
                let sides: Vec<&Seen> = sides.iter().filter(|s| !(drop_base && stays && s.side == Side::Base)).collect();
                if sides.is_empty() {
                    return None;
                }
                let (hit, packages) = if sides.iter().any(|s| self.holds(s, file)) {
                    (Hit::Direct, Vec::new())
                } else if sides.iter().any(|s| any_match(&s.block.depends_on, file) || s.behavior.e2e.as_ref().and_then(|rule| rule.when.as_ref()).is_some_and(|when| any_match(when, file))) {
                    (Hit::Dependency, Vec::new())
                } else {
                    (Hit::Consumer, consumed(file)?)
                };
                Some(Why { hit, file: Some(file.clone()), packages, reference: None })
            })
            .collect()
    }

    fn cost_of(&self, cost: Option<&Cost>, run: &str, ready: Option<&str>) -> (ItemCost, bool) {
        let Some(cost) = cost else {
            return (ItemCost { secs: None, starts: None, basis: "unknown".to_string() }, false);
        };
        let against = [Some(run), ready]
            .into_iter()
            .flatten()
            .flat_map(|command| (self.scan)(command))
            .find(|sign| !cost.starts.contains(&sign.start));
        let basis = match &against {
            Some(sign) => format!("contradicted: {} starts {}", sign.place(), sign.start.word()),
            None => "declared".to_string(),
        };
        (ItemCost { secs: Some(cost.secs), starts: Some(cost.starts.clone()), basis }, against.is_some())
    }

    fn refused(&self, behavior: &Behavior, check: &Check) -> bool {
        let Some(outward) = self.outward else { return false };
        let had = || {
            let behaviors = self.base.values().filter_map(|page| block(Some(page))).flat_map(|b| &b.behaviors);
            behaviors.filter(|b| b.id == behavior.id).flat_map(|b| &b.checks).any(|c| c.id == check.id && c.run == check.run && c.ready == check.ready)
        };
        [Some(check.run.as_str()), check.ready.as_deref()].into_iter().flatten().any(outward) && !had()
    }

    fn item(&self, feature: &str, seen: &Seen, check: &Check, why: &Why, state: State) -> Item {
        let behavior = seen.behavior;
        let refused = seen.side == Side::Candidate && self.refused(behavior, check);
        Item {
            feature: Some(feature.to_string()),
            behavior: behavior.id.clone(),
            entry: behavior.line.clone(),
            criteria: behavior.criteria.clone(),
            check: check.id.clone(),
            method: Some(check.method),
            run: check.run.clone(),
            observe: check.observe.clone().or_else(|| behavior.observe.clone()).or_else(|| behavior.result.clone()),
            why: why.clone(),
            cost: self.cost_of(check.cost.as_ref(), &check.run, check.ready.as_deref()).0,
            state: if refused { State::Missing(Gone::RunRefused) } else { state },
            actual_ms: None,
            exit: None,
            evidence: Vec::new(),
            reused_from: None,
            spec: Spec { expect: check.expect.clone(), timeout_secs: check.timeout_secs, ready: check.ready.clone(), risk: behavior.risk },
        }
    }

    fn duty(&self, stage: Stage, changed: &[String], behavior: &Behavior, check: &Check, why: &Why) -> State {
        let full_only = check.stage == CheckStage::Full;
        match (stage, check.method) {
            (Stage::Full, _) => State::Planned,
            (_, _) if full_only => State::Deferred(Defer::FullOnly),
            (Stage::Quick, Method::E2e) => State::Deferred(Defer::NeedsE2e),
            (Stage::Affected, Method::E2e) => {
                let wanted = match behavior.e2e.as_ref().and_then(|rule| rule.when.as_ref()) {
                    Some(when) => changed.iter().any(|f| any_match(when, f)),
                    None => behavior.risk == Some(Risk::High) && why.hit == Hit::Direct,
                };
                if wanted {
                    State::Planned
                } else {
                    State::Deferred(Defer::E2eNotNeeded)
                }
            }
            (Stage::Quick | Stage::Affected, _) => State::Planned,
        }
    }

    fn behavior_items(&self, changed: &[String], feature: &str, sides: &[&Seen], why: &Why, out: &mut Plan) {
        let mut items: Vec<(Item, &Check, Side)> = Vec::new();
        let ordered = sides.iter().filter(|s| s.side == Side::Candidate).chain(sides.iter().filter(|s| s.side == Side::Base));
        for seen in ordered {
            for check in &seen.behavior.checks {
                let state = self.duty(self.stage, changed, seen.behavior, check, why);
                let same = items.iter().position(|(i, _, _)| i.check == check.id);
                match (seen.side, same) {
                    (Side::Base, Some(at)) if state != State::Planned || (items[at].0.state == State::Planned && items[at].1.keeps(check)) => {}
                    (Side::Base, Some(at)) => {
                        let mut kept = self.item(feature, seen, check, why, state);
                        if !matches!(items[at].0.state, State::Deferred(_)) {
                            kept.check = format!("{}@base", check.id);
                        } else {
                            items.remove(at);
                        }
                        items.push((kept, check, seen.side));
                    }
                    _ => items.push((self.item(feature, seen, check, why, state), check, seen.side)),
                }
            }
        }
        for (item, _, side) in items {
            if side == Side::Base {
                out.from_base.insert((item.feature.clone(), item.behavior.clone(), item.check.clone()));
            }
            match item.state {
                State::Planned | State::Passed | State::Failed(_) | State::Unjudged(_) | State::Missing(_) => out.planned.push(item),
                State::Deferred(_) => out.deferred.push(item),
            }
        }
    }

    fn keeps_expected(&self, is: &Check, was: &Check, moved: bool) -> bool {
        keeps_items(&is.expect, &was.expect) && (moved || same_as(&was.expect).all(|file| same_as(&is.expect).any(|now| now == file) || self.holds_content(is, file)))
    }

    fn lost(&self, changed: &[String], feature: &str, was: Home, now: Home, moved: bool) -> Vec<Loss> {
        let id = &was.behavior.id;
        let token = Token::changed(feature, was.behavior, now.behavior);
        let loss = |why: String, closes: Closes| Loss { behavior: id.clone(), why, closes };
        let technical = |why: String| loss(why, Closes::Approval);
        let business = |why: String| loss(why, Closes::Decision(token.clone()));
        let mut out = Vec::new();
        let new_paths = now.block.paths_of(now.behavior);
        let needs: Vec<Pattern> = now.block.depends_on.iter().chain(new_paths).cloned().collect();
        if self.narrowed(was.block.paths_of(was.behavior), new_paths, moved) || self.narrowed(&was.block.depends_on, &needs, false) {
            out.push(technical("a path or a dependency of the behavior is gone".to_string()));
        }
        if self.entry_dropped(was.behavior, now) {
            out.push(technical("an entry point of the behavior is gone".to_string()));
        }
        if now.behavior.risk < was.behavior.risk {
            out.push(business("the risk is lower".to_string()));
        }
        if was.behavior.criteria.iter().any(|c| !now.behavior.criteria.contains(c)) {
            out.push(business("a criterion is gone".to_string()));
        }
        if was.behavior.result.is_some() && was.behavior.result != now.behavior.result && self.touches(changed, was) {
            out.push(business("the result is different".to_string()));
        }
        for check in &was.behavior.checks {
            let is = now.behavior.checks.iter().find(|c| c.id == check.id);
            let edited = self.rewritten(changed, &check.expect);
            for file in same_as(&check.expect) {
                let left = !moved || self.candidate_files.contains(&join("", file));
                let renamed = left && !self.candidate_files.contains(&join("", file)) && is.is_some_and(|is| self.holds_content(is, file));
                if renamed {
                    out.push(technical(format!("the expected file {file} of check {} has a new name", check.id)));
                } else if left && edited.contains(&file) {
                    let at = join("", file);
                    let bytes = |side| (self.content)(side, &at).unwrap_or_default();
                    let token = Token::content(feature, id, &bytes(Side::Base), &bytes(Side::Candidate));
                    out.push(loss(format!("the expected file {file} of check {} is edited or deleted", check.id), Closes::Decision(token)));
                } else if moved && is.is_some_and(|is| !self.holds_content(is, file)) {
                    out.push(technical(format!("the expected file {file} of check {} has no equal file at the candidate", check.id)));
                }
            }
            let different = || format!("check {} is different", check.id);
            match is {
                None => {
                    let held = expectations(now.behavior, &check.id).is_some_and(|now| keeps_items(now, &check.expect));
                    let why = format!("check {} is absent", check.id);
                    out.push(if held { technical(why) } else { business(why) });
                }
                Some(is) if !self.keeps_expected(is, check, moved) => out.push(business(different())),
                Some(is) if !(if moved { is.keeps_moved(check) } else { is.keeps(check) }) => out.push(technical(different())),
                Some(_) => {}
            }
        }
        for (check, expect) in was.behavior.held.iter().filter(|(_, expect)| !expect.is_empty()) {
            if !expectations(now.behavior, check).is_some_and(|now| keeps_items(now, expect)) && self.touches(changed, was) {
                out.push(business(format!("check {check} is absent")));
            }
        }
        let narrowed = match (when_of(was.behavior), when_of(now.behavior)) {
            (Some(old), Some(new)) => self.narrowed(old, new, moved),
            (Some(_), None) => true,
            (None, Some(_)) => was.behavior.risk == Some(Risk::High),
            (None, None) => false,
        };
        if narrowed {
            let why = "the e2e rule is absent or different".to_string();
            out.push(if when_texts(was.behavior) == when_texts(now.behavior) { technical(why) } else { business(why) });
        }
        out
    }

    fn touches(&self, changed: &[String], was: Home) -> bool {
        !self.hits(changed, &[Seen { block: was.block, behavior: was.behavior, side: Side::Base }], false).is_empty()
    }

    fn ended(&self, feature: &str, base: Option<&Behavior>, candidate: Option<&Behavior>) -> bool {
        match candidate {
            Some(now) => deprecated(now) && retires(self.named, feature, base.unwrap_or(now)),
            None => base.is_some_and(|was| retires(self.named, feature, was)),
        }
    }

    fn weakened(&self, changed: &[String], feature: &str) -> (Vec<Loss>, BTreeSet<String>) {
        let (mut lost, mut carried) = (Vec::new(), BTreeSet::new());
        let Some(base) = block(self.base.get(feature)) else { return (lost, carried) };
        for behavior in &base.behaviors {
            let was = Home { block: base, behavior };
            let moved = self.retired(base, behavior);
            let here = home(self.candidate.get(feature), &behavior.id);
            let homes = here.map_or_else(|| self.elsewhere(was), |now| vec![now]);
            if homes.is_empty() {
                let deleted = moved && !self.files_of(was).any(|f| self.renames.contains_key(f));
                if !self.ended(feature, Some(behavior), None) && (!deleted || self.touches(changed, was)) {
                    let closes = Closes::Decision(Token::lost(feature, behavior));
                    lost.push(Loss { behavior: behavior.id.clone(), why: "the behavior is absent at the candidate".to_string(), closes });
                }
                continue;
            }
            if homes.iter().any(|now| self.ended(feature, Some(behavior), Some(now.behavior))) {
                continue;
            }
            let found: Vec<Loss> = homes.iter().flat_map(|now| self.lost(changed, feature, was, *now, moved)).collect();
            if here.is_none() && found.is_empty() {
                carried.insert(behavior.id.clone());
            }
            lost.extend(found);
        }
        (lost, carried)
    }

    fn open(&self, loss: &Loss) -> bool {
        match &loss.closes {
            Closes::Approval => !self.accepted,
            Closes::Decision(token) => !self.named.contains(&token.to_string()),
        }
    }

    fn feature(&self, changed: &[String], feature: &str, out: &mut Plan) -> BTreeSet<String> {
        let base = block(self.base.get(feature));
        let candidate = block(self.candidate.get(feature));
        let gap = |kind, behavior: Option<&str>, detail: String| Gap::new(kind, Some(feature), behavior, detail);
        let (weakened, carried) = self.weakened(changed, feature);
        out.gaps.extend(weakened.iter().map(|loss| {
            let detail = match &loss.closes {
                Closes::Approval => loss.why.clone(),
                Closes::Decision(token) => format!("{}; token {token}", loss.why),
            };
            let mut found = gap(GapKind::MapWeakened, Some(&loss.behavior), detail);
            found.open = self.open(loss);
            found
        }));
        let mut ids: Vec<&str> = candidate.into_iter().chain(base).flat_map(|b| b.behaviors.iter().map(|b| b.id.as_str())).collect();
        let mut listed = BTreeSet::new();
        ids.retain(|id| listed.insert(*id));
        let mut covered = BTreeSet::new();
        let mut hit_page = false;
        for id in ids {
            let mut sides = Vec::new();
            for (block, side) in [(candidate, Side::Candidate), (base, Side::Base)] {
                if let (Some(block), Some(behavior)) = (block, find(block, id)) {
                    sides.push(Seen { block, behavior, side });
                }
            }
            let now = find(candidate, id);
            let gone = now.is_none() && sides.iter().all(|s| self.retired(s.block, s.behavior));
            for entry in now.into_iter().flat_map(entry_points).filter(|entry| !(self.within)(&entry.file)) {
                let detail = format!("{}: the path leads outside the project, so bee does not read it", entry.label());
                out.gaps.push(gap(GapKind::EntryUnresolved, Some(id), detail));
            }
            let ended = match now {
                Some(now) => self.ended(feature, find(base, id), Some(now)),
                None => !carried.contains(id) && self.ended(feature, find(base, id), None),
            };
            if ended {
                out.ended.insert((feature.to_string(), id.to_string()));
            }
            let losses: Vec<&Loss> = weakened.iter().filter(|loss| loss.behavior == id).collect();
            let undecided = losses.iter().any(|loss| matches!(loss.closes, Closes::Decision(_)) && self.open(loss));
            let unsettled = if self.accepted { undecided } else { losses.is_empty() || losses.iter().any(|loss| self.open(loss)) };
            let base_stays = sides.iter().any(|s| s.side == Side::Base && !self.retired(s.block, s.behavior));
            let base_owed = !ended && !carried.contains(id) && if base_stays { unsettled } else { undecided };
            let hits = self.hits(changed, &sides, self.accepted && !base_owed);
            covered.extend(hits.iter().filter(|why| !gone || why.hit == Hit::Direct).filter_map(|why| why.file.clone()));
            let hit = hits.into_iter().min_by_key(|why| why.hit);
            let touched = hit.is_some();
            let why = match (self.stage, hit) {
                (Stage::Full, hit) => hit.unwrap_or(Why { hit: Hit::Full, file: None, packages: Vec::new(), reference: None }),
                (_, Some(hit)) => hit,
                (_, None) => continue,
            };
            if ended {
                continue;
            }
            let owing: Vec<&Seen> = sides.iter().filter(|s| s.side == Side::Candidate || base_owed).collect();
            let Some(first) = owing.first() else { continue };
            hit_page = true;
            self.behavior_items(changed, feature, &owing, &why, out);
            let now = first.behavior;
            for entry in entry_points(now).iter().filter(|entry| (self.within)(&entry.file)) {
                if let Follow::Lost(unclear) = (self.follow)(entry) {
                    out.gaps.push(gap(GapKind::EntryUnresolved, Some(id), format!("{}: {}; the entry stays and the checks of the file run", entry.label(), unclear.detail())));
                }
            }
            if first.block.paths_of(now).is_empty() {
                out.gaps.push(gap(GapKind::NoData, Some(id), "the behavior has no paths".to_string()));
            }
            if touched && self.retired(first.block, now) {
                out.gaps.push(gap(GapKind::StalePath, Some(id), "no file of the behavior is at the candidate".to_string()));
            }
            if now.checks.is_empty() && now.incomplete.is_empty() {
                out.gaps.push(gap(GapKind::NoCheck, Some(id), format!("{NO_CHECK}; hit {}", why.text())));
            }
            let checks: Vec<(&Behavior, &Check)> = owing.iter().flat_map(|s| s.behavior.checks.iter().map(|c| (s.behavior, c))).collect();
            let proven = checks.iter().any(|(behavior, check)| self.duty(Stage::Affected, changed, behavior, check, &why) == State::Planned);
            if self.stage != Stage::Full && !checks.is_empty() && !proven {
                let cause = if checks.iter().all(|(_, c)| c.stage == CheckStage::Full) {
                    "each check of the behavior waits for full"
                } else {
                    "each check of the behavior waits for full or is an e2e check that is not needed"
                };
                out.gaps.push(gap(GapKind::NoCheck, Some(id), format!("{cause}; hit {}", why.text())));
            }
            for (check, field) in &now.incomplete {
                out.gaps.push(gap(GapKind::NoCheck, Some(id), format!("check {check} has no {field}; hit {}", why.text())));
            }
            for check in now.checks.iter().filter(|c| c.cost.is_none()) {
                out.gaps.push(gap(GapKind::NoCost, Some(id), format!("check {} has no cost with secs and starts", check.id)));
            }
            let when = now.e2e.as_ref().and_then(|rule| rule.when.as_ref());
            if when.is_some_and(|when| changed.iter().any(|f| any_match(when, f)))
                && !now.checks.iter().any(|c| c.method == Method::E2e && c.stage == CheckStage::Affected)
            {
                out.gaps.push(gap(GapKind::NoE2eCheck, Some(id), "e2e.when matches and there is no e2e check".to_string()));
            }
        }
        if hit_page {
            let mut globs: BTreeMap<&str, &Pattern> = BTreeMap::new();
            for block in candidate.or(base).into_iter() {
                let behaviors = block.behaviors.iter();
                let own = behaviors.flat_map(|b| b.paths.iter().chain(b.e2e.iter().filter_map(|e| e.when.as_ref()).flatten()));
                globs.extend(block.paths.iter().chain(&block.depends_on).chain(own).map(|p| (p.text.as_str(), p)));
            }
            for (text, pattern) in globs {
                let one = std::slice::from_ref(pattern);
                if !self.matches_a_file(one, self.candidate_files) && !self.matches_a_file(one, self.base_files) {
                    out.gaps.push(gap(GapKind::StalePath, None, format!("glob {text} matches no file at the candidate and the base")));
                }
            }
        }
        covered
    }

    fn required_item(&self, required: &Required) -> Item {
        Item {
            feature: None,
            behavior: required.id.clone(),
            entry: None,
            criteria: Vec::new(),
            check: required.id.clone(),
            method: None,
            run: required.run.clone(),
            observe: None,
            why: Why { hit: Hit::Required, file: None, packages: Vec::new(), reference: None },
            cost: self.cost_of(required.cost.as_ref(), &required.run, None).0,
            state: State::Planned,
            actual_ms: None,
            exit: None,
            evidence: Vec::new(),
            reused_from: None,
            spec: Spec { expect: required.expect.clone(), timeout_secs: required.timeout_secs, ready: None, risk: None },
        }
    }

    fn quick_refusal(&self, item: &Item) -> Option<Defer> {
        let (Some(secs), Some(starts)) = (item.cost.secs, &item.cost.starts) else { return Some(Defer::CostUnknown) };
        if item.cost.basis != "declared" {
            return Some(Defer::CostContradicted);
        }
        (starts.iter().any(|s| *s != Start::Build) || secs > self.config.budget.quick_secs).then_some(Defer::CostHigh)
    }

    fn fit_quick(&self, forced: &BTreeSet<String>, out: &mut Plan) {
        let mut wanted = std::mem::take(&mut out.planned);
        wanted.sort_by_key(|i| (i.why.hit, i.cost.secs));
        let mut spent = 0u64;
        let mut runs = BTreeSet::new();
        for mut item in wanted {
            if item.state != State::Planned || (item.feature.is_none() && forced.contains(&item.check)) {
                out.planned.push(item);
                continue;
            }
            let refusal = self.quick_refusal(&item).or_else(|| {
                let secs = if runs.contains(&item.run) { 0 } else { item.cost.secs.unwrap_or(0) };
                let over = spent.saturating_add(secs) > self.config.budget.quick_secs;
                if !over {
                    spent += secs;
                    runs.insert(item.run.clone());
                }
                over.then_some(Defer::OverBudget)
            });
            match refusal {
                Some(why) => {
                    item.state = State::Deferred(why);
                    out.deferred.push(item);
                }
                None => out.planned.push(item),
            }
        }
    }
}

pub(crate) fn plan(input: &Input) -> Plan {
    let changed: Vec<String> = input.changed.iter().filter(|f| counts(f)).cloned().collect();
    let mut out = Plan::default();
    let page_gap = |kind, feature: Option<&String>, detail: String| Gap::new(kind, feature.map(String::as_str), None, detail);
    if !input.candidate.values().any(|p| matches!(p.body, Body::Block(_))) {
        out.gaps.push(page_gap(GapKind::MapMissing, None, "no feature page has a bee-map block".to_string()));
    }
    for (feature, page) in input.candidate {
        match &page.body {
            Body::Invalid(why) => out.gaps.push(page_gap(GapKind::PageInvalid, Some(feature), why.clone())),
            Body::NoData => out.gaps.push(page_gap(GapKind::NoData, Some(feature), "the page has no bee-map block".to_string())),
            Body::Block(_) => {}
        }
    }
    let mut covered = BTreeSet::new();
    let features: BTreeSet<&String> = input.candidate.keys().chain(input.base.keys()).collect();
    for feature in features {
        covered.extend(input.feature(&changed, feature, &mut out));
    }
    let code: Vec<&String> = changed.iter().filter(|f| is_code_path(f)).collect();
    for file in code.iter().filter(|f| !covered.contains(**f)) {
        out.gaps.push(Gap::new(GapKind::Unmapped, None, None, "no behavior covers this changed code file".to_string()).on(file));
    }
    let mut forced = BTreeSet::new();
    let mut duties: Vec<(&Required, Side, bool)> = input.config.required.iter().map(|r| (r, Side::Candidate, false)).collect();
    for was in input.base_required {
        let now = input.config.required.iter().find(|r| r.id == was.id);
        for file in input.rewritten(&changed, &was.expect) {
            out.gaps.push(Gap::new(GapKind::MapWeakened, None, Some(&was.id), format!("the expected file {file} of the required item is edited or deleted")));
        }
        if now.is_some_and(|now| now.keeps(was)) {
            continue;
        }
        let change = if now.is_some() { "different" } else { "absent" };
        out.gaps.push(Gap::new(GapKind::MapWeakened, None, Some(&was.id), format!("the required item of the config is {change}")));
        if !input.accepted {
            duties.push((was, Side::Base, now.is_some()));
        }
    }
    for (required, side, second) in duties {
        let applies = input.stage == Stage::Full
            || match &required.when {
                Some(when) => changed.iter().any(|f| any_match(when, f)),
                None => !code.is_empty(),
            };
        if !applies {
            continue;
        }
        let mut item = input.required_item(required);
        if second {
            item.check = format!("{}@base", required.id);
        }
        if side == Side::Base {
            out.from_base.insert((None, item.behavior.clone(), item.check.clone()));
        }
        if required.stage == Stage::Quick {
            forced.insert(item.check.clone());
        }
        if required.stage == Stage::Full && input.stage != Stage::Full {
            item.state = State::Deferred(Defer::FullOnly);
            out.deferred.push(item);
        } else {
            out.planned.push(item);
        }
    }
    for gap in &mut out.gaps {
        if (gap.kind == GapKind::MapMissing && code.is_empty()) || (gap.kind == GapKind::MapWeakened && gap.feature.is_none() && input.accepted) {
            gap.open = false;
        }
    }
    if input.stage == Stage::Quick {
        input.fit_quick(&forced, &mut out);
    }
    out.files = changed;
    out
}
