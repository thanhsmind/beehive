use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt, StoreRoots};
use crate::verbs::knowledge::{cwd_store_root, emit_no_root_error_at};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report outcomes";

struct Opts {
    feature: Option<String>,
    root: Option<PathBuf>,
    json: bool,
    by_feature: bool,
    since: Option<DateTime<Utc>>,
    outliers: bool,
}

impl Opts {
    fn start(&self, cwd: &Path) -> PathBuf {
        match &self.root {
            Some(r) => cwd.join(r),
            None => cwd.to_path_buf(),
        }
    }
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut feature = None;
    let mut root = None;
    let mut json = false;
    let mut by_feature = false;
    let mut since = None;
    let mut outliers = false;
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i];
        if tok == "--json" {
            json = true;
            i += 1;
            continue;
        }
        if tok == "--by-feature" {
            by_feature = true;
            i += 1;
            continue;
        }
        if tok == "--outliers" {
            outliers = true;
            i += 1;
            continue;
        }
        if tok == "--since" {
            i += 1;
            since = Some(parse_since(toks.get(i)?, Utc::now())?);
            i += 1;
            continue;
        }
        if let Some(val) = tok.strip_prefix("--since=") {
            since = Some(parse_since(val, Utc::now())?);
            i += 1;
            continue;
        }
        if tok == "--feature" {
            i += 1;
            feature = Some(toks.get(i)?.to_string());
            i += 1;
            continue;
        }
        if let Some(val) = tok.strip_prefix("--feature=") {
            feature = Some(val.to_string());
            i += 1;
            continue;
        }
        if tok == "--root" {
            i += 1;
            root = Some(PathBuf::from(toks.get(i)?));
            i += 1;
            continue;
        }
        if let Some(val) = tok.strip_prefix("--root=") {
            root = Some(PathBuf::from(val));
            i += 1;
            continue;
        }
        return None;
    }
    Some(Opts { feature, root, json, by_feature, since, outliers })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "outcomes" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => return fail(Path::new("."), opts.json, "bad_cwd", format!("bee {CMD}: {e}"), t0),
    };
    let roots = match resolve_store_root_worktree(&opts.start(&cwd)) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => {
            return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why)
        }
        RootsWt::None => {
            return match &opts.root {
                Some(target) => emit_no_root_error_at(&cwd, target, CMD, opts.json, t0),
                None => emit_no_root_error(&cwd, CMD, opts.json, t0),
            }
        }
    };
    let report = collect_outcomes(&ledger_root(&roots), opts.feature.as_deref());
    if opts.outliers {
        let jobs = read_inputs(&ledger_root(&roots)).jobs;
        let found = outliers(&jobs, opts.feature.as_deref());
        if opts.json {
            println!("{}", jsjson::stringify_pretty(&found.to_json()));
        } else {
            println!("{}", found.to_text());
        }
    } else if opts.by_feature {
        let card = scorecard(&report, &read_inputs(&ledger_root(&roots)), opts.since, opts.feature.as_deref());
        if opts.json {
            println!("{}", jsjson::stringify_pretty(&card.to_json()));
        } else {
            println!("{}", card.to_text());
        }
    } else if opts.json {
        println!("{}", jsjson::stringify_pretty(&render_json(&report)));
    } else {
        println!("{}", render_text(&report));
    }
    let timing_root = match &opts.root {
        Some(_) => cwd_store_root(&cwd),
        None => Some(roots.root.clone()),
    };
    if let Some(root) = timing_root {
        record_timing(&root, CMD, t0, true);
    }
    ExitCode::SUCCESS
}

fn ledger_root(roots: &StoreRoots) -> PathBuf {
    roots.main_root()
}

fn fail(root: &Path, use_json: bool, kind: &'static str, msg: String, t0: Instant) -> ExitCode {
    if use_json {
        println!("{}", jsjson::stringify(&json!({"error": msg, "kind": kind})));
    } else {
        eprintln!("{msg}");
    }
    record_timing(root, CMD, t0, false);
    ExitCode::FAILURE
}

#[derive(Default, Debug)]
struct ReactionMetrics {
    confirm: usize,
    partial: usize,
    challenge: usize,
    blocked: usize,
    null: usize,
    absent: usize,
}

impl ReactionMetrics {
    fn cells_with_record(&self) -> usize {
        self.confirm + self.partial + self.challenge + self.blocked + self.null
    }

    fn changed(&self) -> usize {
        self.partial + self.challenge + self.blocked
    }
}

#[derive(Default, Debug)]
struct DissentMetrics {
    cells_with_record: usize,
    accept: usize,
    reject: usize,
    escalate: usize,
    unanswered: usize,
}

impl DissentMetrics {
    fn total_entries(&self) -> usize {
        self.accept + self.reject + self.escalate + self.unanswered
    }

    fn changed(&self) -> usize {
        self.accept + self.escalate
    }
}

#[derive(Default, Debug)]
struct JudgeMetrics {
    cells_with_record: usize,
    pass: usize,
    needs_revision: usize,
    other: usize,
}

impl JudgeMetrics {
    fn total_entries(&self) -> usize {
        self.pass + self.needs_revision + self.other
    }

    fn changed(&self) -> usize {
        self.needs_revision
    }
}

#[derive(Default, Debug)]
struct LeaderCheckMetrics {
    cells_with_record: usize,
    verdicts: BTreeMap<String, usize>,
}

impl LeaderCheckMetrics {
    fn total_entries(&self) -> usize {
        self.verdicts.values().sum()
    }

    fn changed(&self) -> usize {
        self.verdicts
            .iter()
            .filter(|(k, _)| k.as_str() != "ok")
            .map(|(_, v)| *v)
            .sum()
    }
}

#[derive(Default, Debug)]
struct ReworkMetrics {
    cells_with_record: usize,
}

impl ReworkMetrics {
    fn changed(&self) -> usize {
        self.cells_with_record
    }
}

#[derive(Default, Debug)]
struct RoleRerouteMetrics {
    cells_with_record: usize,
    entries: usize,
}

impl RoleRerouteMetrics {
    fn changed(&self) -> usize {
        self.entries
    }
}

#[derive(Default, Debug)]
struct PlanDepartureMetrics {
    cells_with_record: usize,
    hit_unforeseen_obstacle: usize,
    found_better_route: usize,
    plan_wrong_fact: usize,
    something_else_fixed_first: usize,
    followed_plan: usize,
    other: usize,
}

impl PlanDepartureMetrics {
    fn total_entries(&self) -> usize {
        self.hit_unforeseen_obstacle
            + self.found_better_route
            + self.plan_wrong_fact
            + self.something_else_fixed_first
            + self.followed_plan
            + self.other
    }
}

enum DepartureKind {
    HitUnforeseenObstacle,
    FoundBetterRoute,
    PlanWrongFact,
    SomethingElseFixedFirst,
    FollowedPlan,
    Other,
}

fn departure_text(entry: &Value) -> Option<String> {
    match entry {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Object(m) => {
            if let Some(s) = m.get("kind").and_then(Value::as_str) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            if let Some(s) = m.get("text").and_then(Value::as_str) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            if let Some(s) = m.get("description").and_then(Value::as_str) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            if let Some(s) = m.get("what").and_then(Value::as_str) {
                let trimmed = s.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            let strings: Vec<&str> = m
                .values()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if !strings.is_empty() {
                Some(strings.join(" "))
            } else {
                let s = entry.to_string();
                if s.trim().is_empty() {
                    None
                } else {
                    Some(s)
                }
            }
        }
        _ => None,
    }
}

fn classify_departure(entry: &Value) -> Option<DepartureKind> {
    let text = departure_text(entry)?;
    let lower = text.to_lowercase();
    if lower.contains("hit an unforeseen obstacle") {
        Some(DepartureKind::HitUnforeseenObstacle)
    } else if lower.contains("found a better route") {
        Some(DepartureKind::FoundBetterRoute)
    } else if lower.contains("the plan was wrong about a fact") {
        Some(DepartureKind::PlanWrongFact)
    } else if lower.contains("something else had to be fixed first") {
        Some(DepartureKind::SomethingElseFixedFirst)
    } else if lower.contains("followed the plan") {
        Some(DepartureKind::FollowedPlan)
    } else {
        Some(DepartureKind::Other)
    }
}

#[derive(Default, Debug)]
struct OutcomesReport {
    feature: Option<String>,
    cells_scanned: usize,
    unreadable: Vec<String>,
    reaction: ReactionMetrics,
    dissent: DissentMetrics,
    judge: JudgeMetrics,
    leader_check: LeaderCheckMetrics,
    rework: ReworkMetrics,
    role_reroute: RoleRerouteMetrics,
    plan_departure: PlanDepartureMetrics,
    tallies: BTreeMap<String, CellTally>,
    fixes: BTreeMap<String, usize>,
}

pub(crate) fn find_cell_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let cells_dir = root.join(".bee").join("cells");
    if let Ok(entries) = std::fs::read_dir(&cells_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && let Some(name) = path.file_name().and_then(|n| n.to_str())
                    && name.ends_with(".json") && !name.starts_with('.') {
                        files.push(path);
                    }
        }
    }
    let archive_dir = cells_dir.join("archive");
    if let Ok(feat_entries) = std::fs::read_dir(&archive_dir) {
        for feat_entry in feat_entries.flatten() {
            let feat_path = feat_entry.path();
            if feat_path.is_dir()
                && let Ok(cell_entries) = std::fs::read_dir(&feat_path) {
                    for cell_entry in cell_entries.flatten() {
                        let path = cell_entry.path();
                        if path.is_file()
                            && let Some(name) = path.file_name().and_then(|n| n.to_str())
                                && name.ends_with(".json") && !name.starts_with('.') {
                                    files.push(path);
                                }
                    }
                }
        }
    }
    files.sort();
    files
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(_) => true,
    }
}

fn collect_outcomes(root: &Path, feature_filter: Option<&str>) -> OutcomesReport {
    let mut report = OutcomesReport {
        feature: feature_filter.map(str::to_string),
        cells_scanned: 0,
        unreadable: Vec::new(),
        reaction: ReactionMetrics::default(),
        dissent: DissentMetrics::default(),
        judge: JudgeMetrics::default(),
        leader_check: LeaderCheckMetrics::default(),
        rework: ReworkMetrics::default(),
        role_reroute: RoleRerouteMetrics::default(),
        plan_departure: PlanDepartureMetrics::default(),
        tallies: BTreeMap::new(),
        fixes: BTreeMap::new(),
    };
    let files = find_cell_files(root);
    for file in files {
        let raw = match std::fs::read_to_string(&file) {
            Ok(s) => s,
            Err(_) => {
                report.unreadable.push(file.display().to_string());
                continue;
            }
        };
        let val: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => {
                report.unreadable.push(file.display().to_string());
                continue;
            }
        };
        let Some(obj) = val.as_object() else {
            report.unreadable.push(file.display().to_string());
            continue;
        };
        if let Some(target) = obj.get("fixes_feature").and_then(Value::as_str) {
            *report.fixes.entry(target.to_string()).or_insert(0) += 1;
        }
        if let Some(feat) = feature_filter {
            let cell_feat = obj.get("feature").and_then(Value::as_str);
            if cell_feat != Some(feat) {
                continue;
            }
        }
        report.cells_scanned += 1;

        let trace_obj = obj.get("trace").and_then(Value::as_object);

        match trace_obj.and_then(|t| t.get("reaction")) {
            None => report.reaction.absent += 1,
            Some(Value::Null) => report.reaction.null += 1,
            Some(Value::String(s)) => {
                match s.trim().to_lowercase().as_str() {
                    "confirm" => report.reaction.confirm += 1,
                    "partial" => report.reaction.partial += 1,
                    "challenge" => report.reaction.challenge += 1,
                    "blocked" => report.reaction.blocked += 1,
                    _ => report.reaction.null += 1,
                }
            }
            Some(_) => report.reaction.null += 1,
        }

        if let Some(dissent_arr) = trace_obj.and_then(|t| t.get("dissent")).and_then(Value::as_array)
            && !dissent_arr.is_empty() {
                report.dissent.cells_with_record += 1;
                for entry in dissent_arr {
                    let verdict = entry.as_object().and_then(|e| e.get("verdict")).and_then(Value::as_str);
                    match verdict.map(|v| v.trim().to_lowercase()).as_deref() {
                        Some("accept") => report.dissent.accept += 1,
                        Some("reject") => report.dissent.reject += 1,
                        Some("escalate") => report.dissent.escalate += 1,
                        _ => report.dissent.unanswered += 1,
                    }
                }
            }

        if let Some(judge_arr) = trace_obj.and_then(|t| t.get("semantic_judge")).and_then(Value::as_array)
            && !judge_arr.is_empty() {
                report.judge.cells_with_record += 1;
                for entry in judge_arr {
                    let verdict = entry.as_object().and_then(|e| e.get("verdict")).and_then(Value::as_str);
                    match verdict {
                        Some("PASS") => report.judge.pass += 1,
                        Some("NEEDS_REVISION") => report.judge.needs_revision += 1,
                        _ => report.judge.other += 1,
                    }
                }
            }

        if let Some(leader_arr) = trace_obj.and_then(|t| t.get("leader_check")).and_then(Value::as_array)
            && !leader_arr.is_empty() {
                report.leader_check.cells_with_record += 1;
                for entry in leader_arr {
                    let verdict = entry.as_object().and_then(|e| e.get("verdict")).and_then(Value::as_str).unwrap_or("unknown");
                    *report.leader_check.verdicts.entry(verdict.to_string()).or_insert(0) += 1;
                }
            }

        let reworked = ["reopened_for_rework", "reopened_at"]
            .iter()
            .any(|k| trace_obj.and_then(|t| t.get(*k)).is_some_and(is_truthy));
        if reworked {
            report.rework.cells_with_record += 1;
        }

        if let Some(reroute_arr) = obj.get("role_reroutes").and_then(Value::as_array)
            && !reroute_arr.is_empty() {
                report.role_reroute.cells_with_record += 1;
                report.role_reroute.entries += reroute_arr.len();
            }

        if let Some(dev_arr) = trace_obj.and_then(|t| t.get("deviations")).and_then(Value::as_array) {
            let mut cell_has_departure = false;
            for entry in dev_arr {
                if let Some(kind) = classify_departure(entry) {
                    cell_has_departure = true;
                    match kind {
                        DepartureKind::HitUnforeseenObstacle => {
                            report.plan_departure.hit_unforeseen_obstacle += 1;
                        }
                        DepartureKind::FoundBetterRoute => {
                            report.plan_departure.found_better_route += 1;
                        }
                        DepartureKind::PlanWrongFact => {
                            report.plan_departure.plan_wrong_fact += 1;
                        }
                        DepartureKind::SomethingElseFixedFirst => {
                            report.plan_departure.something_else_fixed_first += 1;
                        }
                        DepartureKind::FollowedPlan => {
                            report.plan_departure.followed_plan += 1;
                        }
                        DepartureKind::Other => {
                            report.plan_departure.other += 1;
                        }
                    }
                }
            }
            if cell_has_departure {
                report.plan_departure.cells_with_record += 1;
            }
        }

        if let Some(feat) = obj.get("feature").and_then(Value::as_str) {
            report.tallies.entry(feat.to_string()).or_default().add(obj, reworked);
        }
    }
    report
}

type Stamp = DateTime<Utc>;

#[derive(Default, Debug)]
struct CellTally {
    cells: usize,
    reworked: usize,
    judge_records: usize,
    judge_revisions: usize,
    with_reaction: usize,
    newest_capped: Option<Stamp>,
}

impl CellTally {
    fn add(&mut self, cell: &Map<String, Value>, reworked: bool) {
        self.cells += 1;
        if reworked {
            self.reworked += 1;
        }
        let trace = cell.get("trace").and_then(Value::as_object);
        if let Some(judges) = trace.and_then(|t| t.get("semantic_judge")).and_then(Value::as_array) {
            for entry in judges {
                self.judge_records += 1;
                if entry.get("verdict").and_then(Value::as_str) == Some("NEEDS_REVISION") {
                    self.judge_revisions += 1;
                }
            }
        }
        if trace
            .and_then(|t| t.get("reaction"))
            .and_then(Value::as_str)
            .is_some_and(|r| !r.trim().is_empty())
        {
            self.with_reaction += 1;
        }
        let capped = trace
            .and_then(|t| t.get("capped_at"))
            .and_then(Value::as_str)
            .and_then(parse_stamp);
        self.newest_capped = self.newest_capped.max(capped);
    }
}

struct GateRow {
    feature: String,
    bypass: bool,
    reopen: bool,
    human: bool,
}

struct JobUsage {
    job_id: String,
    feature: String,
    role: Option<String>,
    has_cell: bool,
    has_usage: bool,
    cost_usd: Option<f64>,
    total_tokens: Option<u64>,
}

#[derive(Default, Clone, Copy)]
struct HumanCounts {
    gates: usize,
    owner_input: usize,
    waiting_on: usize,
}

impl HumanCounts {
    fn total(&self) -> usize {
        self.gates + self.owner_input + self.waiting_on
    }
}

#[derive(Default)]
struct ScoreInputs {
    lanes: BTreeMap<String, Stamp>,
    closes: BTreeMap<String, Stamp>,
    gate_rows: Vec<GateRow>,
    jobs: Vec<JobUsage>,
    leader_tokens: BTreeMap<String, u64>,
    human: Option<BTreeMap<String, HumanCounts>>,
}

fn parse_stamp(s: &str) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

pub(crate) fn parse_since(s: &str, now: Stamp) -> Option<Stamp> {
    if let Some(stamp) = parse_stamp(s) {
        return Some(stamp);
    }
    if let Ok(day) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return day.and_hms_opt(0, 0, 0).map(|n| n.and_utc());
    }
    let unit = s.chars().last()?;
    let count: u32 = s[..s.len() - unit.len_utf8()].parse().ok()?;
    let per_unit: i64 = match unit {
        'w' => 604_800,
        'd' => 86_400,
        'h' => 3_600,
        'm' => 60,
        _ => return None,
    };
    now.checked_sub_signed(Duration::seconds(i64::from(count) * per_unit))
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
}

fn read_object(path: &Path) -> Option<Map<String, Value>> {
    match serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn read_inputs(root: &Path) -> ScoreInputs {
    let bee = root.join(".bee");
    let mut inputs = ScoreInputs::default();
    for path in json_files(&bee.join("lanes")) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        if let Some(lane) = read_object(&path) {
            let name = lane.get("feature").and_then(Value::as_str).unwrap_or(&stem).to_string();
            if let Some(at) = lane.get("created_at").and_then(Value::as_str).and_then(parse_stamp) {
                inputs.lanes.insert(name, at);
            }
        }
    }
    for path in json_files(&bee.join("usage")) {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let Some(record) = read_object(&path) else { continue };
        if let Some(at) = record.get("closed_at").and_then(Value::as_str).and_then(parse_stamp) {
            inputs.closes.insert(stem.clone(), at);
        }
        let totals = record.get("totals");
        let part = |who: &str| totals.and_then(|t| t.get(who)).and_then(|w| w.get("total")).and_then(Value::as_u64);
        let (main, subagents) = (part("main"), part("subagents"));
        if main.is_some() || subagents.is_some() {
            inputs.leader_tokens.insert(stem, main.unwrap_or(0) + subagents.unwrap_or(0));
        }
    }
    if let Ok(raw) = std::fs::read_to_string(bee.join("audit.jsonl")) {
        let mut human: BTreeMap<String, HumanCounts> = BTreeMap::new();
        for line in raw.lines() {
            let Ok(Value::Object(row)) = serde_json::from_str::<Value>(line) else { continue };
            let kind = row.get("kind").and_then(Value::as_str);
            let feature = row.get("feature").and_then(Value::as_str);
            if let (Some(kind), Some(feature)) = (kind, feature) {
                let note = row.get("note").and_then(Value::as_str).unwrap_or_default();
                let counts = human.entry(feature.to_string()).or_default();
                match kind {
                    "gate" if human_actor(note) => counts.gates += 1,
                    "owner-input" => counts.owner_input += 1,
                    "waiting-on" => counts.waiting_on += 1,
                    _ => {}
                }
            }
            if let (Some(kind @ ("gate" | "gate-bypass")), Some(feature)) = (kind, feature) {
                let note = row.get("note").and_then(Value::as_str).unwrap_or_default();
                inputs.gate_rows.push(GateRow {
                    feature: feature.to_string(),
                    bypass: kind == "gate-bypass",
                    reopen: note.contains(" set to false"),
                    human: human_actor(note),
                });
            }
        }
        inputs.human = Some(human);
    }
    if let Ok(entries) = std::fs::read_dir(bee.join("mailbox")) {
        let mut jobs: Vec<PathBuf> = entries.flatten().map(|e| e.path().join("job.json")).collect();
        jobs.sort();
        for path in jobs {
            let Some(job) = read_object(&path) else { continue };
            let usage = job.get("usage").and_then(Value::as_object);
            let text = |key: &str| job.get(key).and_then(Value::as_str).filter(|v| !v.is_empty());
            inputs.jobs.push(JobUsage {
                job_id: path
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string(),
                feature: text("feature").unwrap_or_default().to_string(),
                role: text("role").map(str::to_string),
                has_cell: text("cell_id").is_some(),
                has_usage: usage.is_some(),
                cost_usd: usage.and_then(|u| u.get("cost_usd")).and_then(Value::as_f64),
                total_tokens: usage.and_then(|u| u.get("total_tokens")).and_then(Value::as_u64),
            });
        }
    }
    inputs
}

fn human_actor(note: &str) -> bool {
    note.rsplit_once(" by ").is_some_and(|(_, actor)| {
        let actor = actor.trim();
        !actor.is_empty() && actor != "auto"
    })
}

fn pct(num: usize, den: usize) -> Option<f64> {
    (den > 0).then(|| (num as f64 / den as f64 * 1000.0).round() / 10.0)
}

fn cycle_secs(created: Option<Stamp>, closed: Option<Stamp>, capped: Option<Stamp>) -> Option<i64> {
    let end = closed.or(capped)?;
    Some((end - created?).num_seconds().max(0))
}

fn gate_reopens(rows: &[GateRow], feature: &str) -> Option<usize> {
    let mine: Vec<&GateRow> = rows.iter().filter(|r| r.feature == feature).collect();
    let audited = mine.iter().any(|r| !r.bypass);
    (!mine.is_empty()).then(|| mine.iter().filter(|r| r.reopen && (!audited || !r.bypass)).count())
}

fn owner_rejections(rows: &[GateRow], feature: &str) -> usize {
    let mine: Vec<&GateRow> = rows.iter().filter(|r| r.feature == feature).collect();
    let audited = mine.iter().any(|r| !r.bypass);
    mine.iter().filter(|r| r.reopen && r.human && !r.bypass && audited).count()
}

fn fix_first(fixes: &BTreeMap<String, usize>, feature: &str) -> Option<usize> {
    (!fixes.is_empty()).then(|| fixes.get(feature).copied().unwrap_or(0))
}

fn job_cost(jobs: &[JobUsage], feature: &str) -> Option<f64> {
    let costs: Vec<f64> = jobs.iter().filter(|j| j.feature == feature).filter_map(|j| j.cost_usd).collect();
    (!costs.is_empty()).then(|| costs.iter().sum())
}

fn job_tokens(jobs: &[JobUsage], feature: &str) -> Option<u64> {
    let tokens: Vec<u64> = jobs.iter().filter(|j| j.feature == feature).filter_map(|j| j.total_tokens).collect();
    (!tokens.is_empty()).then(|| tokens.iter().sum())
}

fn job_share(jobs: &[JobUsage], feature: &str, has: impl Fn(&JobUsage) -> bool) -> Option<f64> {
    let mine: Vec<&JobUsage> = jobs.iter().filter(|j| j.feature == feature).collect();
    pct(mine.iter().filter(|j| has(j)).count(), mine.len())
}

struct FeatureRow {
    feature: String,
    created_at: Option<Stamp>,
    closed: bool,
    cells: usize,
    reworked: usize,
    rework_rate: Option<f64>,
    judge_revision_rate: Option<f64>,
    reaction_coverage: Option<f64>,
    cycle_secs: Option<i64>,
    gate_reopens: Option<usize>,
    fix_first: Option<usize>,
    cost_usd: Option<f64>,
    total_tokens: Option<u64>,
    leader_tokens: Option<u64>,
    human: Option<HumanCounts>,
    usage_share: Option<f64>,
    role_share: Option<f64>,
    cell_share: Option<f64>,
}

struct Scorecard {
    rows: Vec<FeatureRow>,
}

fn scorecard(
    report: &OutcomesReport,
    inputs: &ScoreInputs,
    since: Option<Stamp>,
    feature_filter: Option<&str>,
) -> Scorecard {
    let mut names: Vec<&String> = report.tallies.keys().chain(inputs.lanes.keys()).collect();
    names.sort();
    names.dedup();
    let empty = CellTally::default();
    let mut rows: Vec<FeatureRow> = names
        .into_iter()
        .filter(|f| feature_filter.is_none_or(|want| want == f.as_str()))
        .filter_map(|f| {
            let created_at = inputs.lanes.get(f).copied();
            if let Some(bound) = since
                && created_at.is_none_or(|c| c < bound)
            {
                return None;
            }
            let t = report.tallies.get(f).unwrap_or(&empty);
            let closed_at = inputs.closes.get(f).copied();
            Some(FeatureRow {
                feature: f.clone(),
                created_at,
                closed: closed_at.is_some(),
                cells: t.cells,
                reworked: t.reworked,
                rework_rate: pct(t.reworked, t.cells),
                judge_revision_rate: pct(t.judge_revisions, t.judge_records),
                reaction_coverage: pct(t.with_reaction, t.cells),
                cycle_secs: cycle_secs(created_at, closed_at, t.newest_capped),
                gate_reopens: gate_reopens(&inputs.gate_rows, f),
                fix_first: fix_first(&report.fixes, f),
                cost_usd: job_cost(&inputs.jobs, f),
                total_tokens: job_tokens(&inputs.jobs, f),
                leader_tokens: inputs.leader_tokens.get(f).copied(),
                human: inputs.human.as_ref().map(|h| h.get(f).copied().unwrap_or_default()),
                usage_share: job_share(&inputs.jobs, f, |j| j.has_usage),
                role_share: job_share(&inputs.jobs, f, |j| j.role.is_some()),
                cell_share: job_share(&inputs.jobs, f, |j| j.has_cell),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        (a.created_at.is_none(), a.created_at, &a.feature).cmp(&(b.created_at.is_none(), b.created_at, &b.feature))
    });
    Scorecard { rows }
}

const OUTLIER_MIN_JOBS: usize = 8;

struct RoleOutliers {
    role: String,
    jobs: usize,
    threshold_tokens: u64,
    flagged: Vec<(String, String, u64)>,
}

struct Outliers {
    roles: Vec<RoleOutliers>,
    skipped: Vec<(String, usize)>,
}

fn outliers(jobs: &[JobUsage], feature_filter: Option<&str>) -> Outliers {
    let mut by_role: BTreeMap<&str, Vec<(&JobUsage, u64)>> = BTreeMap::new();
    for j in jobs.iter().filter(|j| feature_filter.is_none_or(|f| j.feature == f)) {
        if let (Some(role), Some(tokens)) = (j.role.as_deref(), j.total_tokens.filter(|t| *t > 0)) {
            by_role.entry(role).or_default().push((j, tokens));
        }
    }
    let mut found = Outliers { roles: Vec::new(), skipped: Vec::new() };
    for (role, rows) in by_role {
        if rows.len() < OUTLIER_MIN_JOBS {
            found.skipped.push((role.to_string(), rows.len()));
            continue;
        }
        let logs: Vec<f64> = rows.iter().map(|(_, t)| (*t as f64).ln()).collect();
        let n = logs.len() as f64;
        let mean = logs.iter().sum::<f64>() / n;
        let sd = (logs.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / n).sqrt();
        let limit = mean + 3.0 * sd;
        let flagged = rows
            .iter()
            .zip(&logs)
            .filter(|(_, l)| **l > limit)
            .map(|((j, t), _)| (j.job_id.clone(), j.feature.clone(), *t))
            .collect();
        found.roles.push(RoleOutliers {
            role: role.to_string(),
            jobs: rows.len(),
            threshold_tokens: limit.exp().round() as u64,
            flagged,
        });
    }
    found
}

pub(crate) struct L0Facts {
    pub reopens: BTreeMap<String, usize>,
    pub rejections: BTreeMap<String, usize>,
    pub lines: BTreeMap<String, u64>,
}

pub(crate) fn l0_facts(root: &Path) -> L0Facts {
    let inputs = read_inputs(root);
    let features: BTreeSet<&str> = inputs.gate_rows.iter().map(|r| r.feature.as_str()).collect();
    let rejections = features.iter().map(|f| (f.to_string(), owner_rejections(&inputs.gate_rows, f))).collect();
    let reopens = features
        .into_iter()
        .map(|f| (f.to_string(), gate_reopens(&inputs.gate_rows, f).unwrap_or(0)))
        .collect();
    let lines = outliers(&inputs.jobs, None).roles.into_iter().map(|r| (r.role, r.threshold_tokens)).collect();
    L0Facts { reopens, rejections, lines }
}

impl Outliers {
    fn to_text(&self) -> String {
        let mut lines = vec![format!(
            "token outliers: ln(total_tokens) above mean + 3 standard deviations per role, roles need {OUTLIER_MIN_JOBS} jobs with usage"
        )];
        for r in &self.roles {
            lines.push(format!(
                "{}: {} jobs with usage · threshold {} tokens · outliers {}",
                r.role,
                r.jobs,
                r.threshold_tokens,
                r.flagged.len()
            ));
            for (job, feature, tokens) in &r.flagged {
                let feature = if feature.is_empty() { "no feature" } else { feature };
                lines.push(format!("  {job} ({feature}): {tokens} tokens"));
            }
        }
        if self.roles.is_empty() {
            lines.push("no role has enough jobs with usage".to_string());
        }
        if !self.skipped.is_empty() {
            let named: Vec<String> = self.skipped.iter().map(|(r, n)| format!("{r} ({n})")).collect();
            lines.push(format!("skipped, fewer than {OUTLIER_MIN_JOBS} jobs with usage: {}", named.join(", ")));
        }
        lines.join("\n")
    }

    fn to_json(&self) -> Value {
        let roles: Vec<Value> = self
            .roles
            .iter()
            .map(|r| {
                let flagged: Vec<Value> = r
                    .flagged
                    .iter()
                    .map(|(job, feature, tokens)| json!({"job_id": job, "feature": feature, "total_tokens": tokens}))
                    .collect();
                json!({
                    "role": r.role,
                    "jobs_with_usage": r.jobs,
                    "threshold_tokens": r.threshold_tokens,
                    "outliers": flagged,
                })
            })
            .collect();
        let skipped: Vec<Value> = self.skipped.iter().map(|(r, n)| json!({"role": r, "jobs_with_usage": n})).collect();
        json!({"min_jobs": OUTLIER_MIN_JOBS, "roles": roles, "skipped": skipped})
    }
}

fn fmt_duration(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

fn or_missing<T>(v: Option<T>, fmt: impl Fn(T) -> String) -> String {
    v.map_or_else(|| "not recorded".to_string(), fmt)
}

impl Scorecard {
    fn overall_rework(&self) -> Option<f64> {
        pct(
            self.rows.iter().map(|r| r.reworked).sum(),
            self.rows.iter().map(|r| r.cells).sum(),
        )
    }

    fn header(&self) -> String {
        let closed = self.rows.iter().filter(|r| r.closed).count();
        let rework = match self.overall_rework() {
            Some(r) => format!("rework rate {r}% overall"),
            None => "rework rate not recorded overall".to_string(),
        };
        format!("features: {} (closed {closed}) · {rework}", self.rows.len())
    }

    fn to_text(&self) -> String {
        let mut lines = vec![self.header()];
        for r in &self.rows {
            let percent = |v| or_missing(v, |p: f64| format!("{p}%"));
            lines.push(format!(
                "{}: cells {} · rework {} · judge revisions {} · reactions {} · cycle {} · gate reopens {} · fix-first {} · cost {} · tokens {} · leader tokens {} · human interactions {} · jobs with usage {} · role {} · cell {}",
                r.feature,
                r.cells,
                percent(r.rework_rate),
                percent(r.judge_revision_rate),
                percent(r.reaction_coverage),
                or_missing(r.cycle_secs, fmt_duration),
                or_missing(r.gate_reopens, |n| n.to_string()),
                or_missing(r.fix_first, |n| n.to_string()),
                or_missing(r.cost_usd, |c| format!("${c:.2}")),
                or_missing(r.total_tokens, |n| n.to_string()),
                or_missing(r.leader_tokens, |n| n.to_string()),
                or_missing(r.human, |h| format!(
                    "{} (gates {}, owner input {}, waiting-on {})",
                    h.total(),
                    h.gates,
                    h.owner_input,
                    h.waiting_on
                )),
                percent(r.usage_share),
                percent(r.role_share),
                percent(r.cell_share),
            ));
        }
        lines.join("\n")
    }

    fn to_json(&self) -> Value {
        let features: Vec<Value> = self
            .rows
            .iter()
            .map(|r| {
                json!({
                    "feature": r.feature,
                    "created_at": r.created_at.map(|c| c.to_rfc3339()),
                    "closed": r.closed,
                    "cells": r.cells,
                    "rework_rate": r.rework_rate,
                    "judge_revision_rate": r.judge_revision_rate,
                    "reaction_coverage": r.reaction_coverage,
                    "cycle_time_seconds": r.cycle_secs,
                    "gate_reopens": r.gate_reopens,
                    "fix_first_cells": r.fix_first,
                    "cost_usd": r.cost_usd,
                    "total_tokens": r.total_tokens,
                    "leader_tokens": r.leader_tokens,
                    "human_interactions": r.human.map(|h| json!({
                        "total": h.total(),
                        "human_gates": h.gates,
                        "owner_input": h.owner_input,
                        "waiting_on": h.waiting_on,
                    })),
                    "jobs_with_usage_pct": r.usage_share,
                    "jobs_with_role_pct": r.role_share,
                    "jobs_with_cell_pct": r.cell_share,
                })
            })
            .collect();
        json!({"header": self.header(), "features": features})
    }
}

fn render_text(r: &OutcomesReport) -> String {
    let mut lines = Vec::new();

    if r.reaction.cells_with_record() == 0 {
        lines.push("worker reaction: not recorded".to_string());
    } else {
        lines.push(format!(
            "worker reaction: {} cells ({} changed) — confirm: {}, partial: {}, challenge: {}, blocked: {}, null: {}, absent: {}",
            r.reaction.cells_with_record(),
            r.reaction.changed(),
            r.reaction.confirm,
            r.reaction.partial,
            r.reaction.challenge,
            r.reaction.blocked,
            r.reaction.null,
            r.reaction.absent
        ));
    }

    if r.dissent.cells_with_record == 0 {
        lines.push("dissent: not recorded".to_string());
    } else {
        lines.push(format!(
            "dissent: {} cells, {} records ({} changed) — accept: {}, reject: {}, escalate: {}, unanswered: {}",
            r.dissent.cells_with_record,
            r.dissent.total_entries(),
            r.dissent.changed(),
            r.dissent.accept,
            r.dissent.reject,
            r.dissent.escalate,
            r.dissent.unanswered
        ));
    }

    if r.judge.cells_with_record == 0 {
        lines.push("semantic judge: not recorded".to_string());
    } else {
        lines.push(format!(
            "semantic judge: {} cells, {} records ({} changed) — PASS: {}, NEEDS_REVISION: {}, other: {}",
            r.judge.cells_with_record,
            r.judge.total_entries(),
            r.judge.changed(),
            r.judge.pass,
            r.judge.needs_revision,
            r.judge.other
        ));
    }

    if r.leader_check.cells_with_record == 0 {
        lines.push("leader check: not recorded".to_string());
    } else {
        let v_str = r.leader_check.verdicts.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join(", ");
        lines.push(format!(
            "leader check: {} cells, {} records ({} changed) — {}",
            r.leader_check.cells_with_record,
            r.leader_check.total_entries(),
            r.leader_check.changed(),
            v_str
        ));
    }

    if r.rework.cells_with_record == 0 {
        lines.push("rework: not recorded".to_string());
    } else {
        lines.push(format!(
            "rework: {} cells ({} changed)",
            r.rework.cells_with_record,
            r.rework.changed()
        ));
    }

    if r.role_reroute.cells_with_record == 0 {
        lines.push("role reroute: not recorded".to_string());
    } else {
        lines.push(format!(
            "role reroute: {} cells, {} records ({} changed)",
            r.role_reroute.cells_with_record,
            r.role_reroute.entries,
            r.role_reroute.changed()
        ));
    }

    if r.plan_departure.cells_with_record == 0 {
        lines.push("plan departure: not recorded".to_string());
    } else {
        lines.push(format!(
            "plan departure: {} cells, {} records — hit an unforeseen obstacle: {}, found a better route: {}, the plan was wrong about a fact: {}, something else had to be fixed first: {}, followed the plan: {}, other: {}",
            r.plan_departure.cells_with_record,
            r.plan_departure.total_entries(),
            r.plan_departure.hit_unforeseen_obstacle,
            r.plan_departure.found_better_route,
            r.plan_departure.plan_wrong_fact,
            r.plan_departure.something_else_fixed_first,
            r.plan_departure.followed_plan,
            r.plan_departure.other
        ));
    }

    if !r.unreadable.is_empty() {
        lines.push(format!("unreadable: {} ({})", r.unreadable.len(), r.unreadable.join(", ")));
    }

    lines.join("\n")
}

fn render_json(r: &OutcomesReport) -> Value {
    let mut m = Map::new();
    m.insert(
        "feature".into(),
        match &r.feature {
            Some(f) => Value::String(f.clone()),
            None => Value::Null,
        },
    );
    m.insert("cells_scanned".into(), json!(r.cells_scanned));
    m.insert("unreadable".into(), json!(r.unreadable));

    m.insert(
        "reaction".into(),
        json!({
            "recorded": r.reaction.cells_with_record() > 0,
            "cells_with_record": r.reaction.cells_with_record(),
            "records": r.reaction.cells_with_record(),
            "changed": r.reaction.changed(),
            "confirm": r.reaction.confirm,
            "partial": r.reaction.partial,
            "challenge": r.reaction.challenge,
            "blocked": r.reaction.blocked,
            "null": r.reaction.null,
            "absent": r.reaction.absent,
        }),
    );

    m.insert(
        "dissent".into(),
        json!({
            "recorded": r.dissent.cells_with_record > 0,
            "cells_with_record": r.dissent.cells_with_record,
            "records": r.dissent.total_entries(),
            "changed": r.dissent.changed(),
            "accept": r.dissent.accept,
            "reject": r.dissent.reject,
            "escalate": r.dissent.escalate,
            "unanswered": r.dissent.unanswered,
            "verdicts": {
                "accept": r.dissent.accept,
                "reject": r.dissent.reject,
                "escalate": r.dissent.escalate,
                "unanswered": r.dissent.unanswered,
            }
        }),
    );

    m.insert(
        "semantic_judge".into(),
        json!({
            "recorded": r.judge.cells_with_record > 0,
            "cells_with_record": r.judge.cells_with_record,
            "records": r.judge.total_entries(),
            "changed": r.judge.changed(),
            "PASS": r.judge.pass,
            "NEEDS_REVISION": r.judge.needs_revision,
            "other": r.judge.other,
            "verdicts": {
                "PASS": r.judge.pass,
                "NEEDS_REVISION": r.judge.needs_revision,
                "other": r.judge.other,
            }
        }),
    );

    m.insert(
        "leader_check".into(),
        json!({
            "recorded": r.leader_check.cells_with_record > 0,
            "cells_with_record": r.leader_check.cells_with_record,
            "records": r.leader_check.total_entries(),
            "changed": r.leader_check.changed(),
            "verdicts": r.leader_check.verdicts,
        }),
    );

    m.insert(
        "rework".into(),
        json!({
            "recorded": r.rework.cells_with_record > 0,
            "cells_with_record": r.rework.cells_with_record,
            "records": r.rework.cells_with_record,
            "changed": r.rework.changed(),
        }),
    );

    m.insert(
        "role_reroute".into(),
        json!({
            "recorded": r.role_reroute.cells_with_record > 0,
            "cells_with_record": r.role_reroute.cells_with_record,
            "records": r.role_reroute.entries,
            "changed": r.role_reroute.changed(),
        }),
    );

    m.insert(
        "plan_departure".into(),
        json!({
            "recorded": r.plan_departure.cells_with_record > 0,
            "cells_with_record": r.plan_departure.cells_with_record,
            "records": r.plan_departure.total_entries(),
            "hit an unforeseen obstacle": r.plan_departure.hit_unforeseen_obstacle,
            "found a better route": r.plan_departure.found_better_route,
            "the plan was wrong about a fact": r.plan_departure.plan_wrong_fact,
            "something else had to be fixed first": r.plan_departure.something_else_fixed_first,
            "followed the plan": r.plan_departure.followed_plan,
            "other": r.plan_departure.other,
            "kinds": {
                "hit an unforeseen obstacle": r.plan_departure.hit_unforeseen_obstacle,
                "found a better route": r.plan_departure.found_better_route,
                "the plan was wrong about a fact": r.plan_departure.plan_wrong_fact,
                "something else had to be fixed first": r.plan_departure.something_else_fixed_first,
                "followed the plan": r.plan_departure.followed_plan,
                "other": r.plan_departure.other,
            }
        }),
    );

    Value::Object(m)
}
