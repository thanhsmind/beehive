use crate::hooks::write_guard::{glob_match, glob_tokens};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::state as bstate;
use crate::verbs::cells::{floor_rows, normalize_cell_path, rigor_lane_rank, BUILT_IN_SOURCE};
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

const CMD: &str = "policy report";
const DEFAULT_LOOSEN_AFTER: usize = 10;
const DEFAULT_WINDOW_DAYS: i64 = 30;
const SMALL_RANK: u8 = 2;
const TOP_RANK: u8 = 4;

type Stamp = DateTime<Utc>;

pub(crate) struct PolicyRow {
    pub(crate) glob: String,
    pub(crate) min_lane: String,
    pub(crate) since: Option<Stamp>,
    pub(crate) reason: Option<String>,
    pub(crate) permanent: bool,
    pub(crate) repo: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IncidentSource {
    FixFirst,
    ReviewP1,
    Revert,
}

impl IncidentSource {
    fn label(self) -> &'static str {
        match self {
            IncidentSource::FixFirst => "fix-first",
            IncidentSource::ReviewP1 => "review-p1",
            IncidentSource::Revert => "revert",
        }
    }
}

#[derive(Clone)]
pub(crate) struct Incident {
    pub(crate) source: IncidentSource,
    pub(crate) at: Stamp,
    pub(crate) paths: Vec<String>,
    pub(crate) reference: String,
    pub(crate) feature: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Verdict {
    Tighten { to_lane: &'static str },
    Loosen { to_lane: Option<&'static str> },
    Hold { clean: usize, needed: usize },
    NotMeasurable,
}

pub(crate) struct RowReport {
    pub(crate) row: PolicyRow,
    pub(crate) verdict: Verdict,
    pub(crate) clean_runs: usize,
    pub(crate) incidents: Vec<Incident>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct AddProposal {
    pub(crate) glob: String,
    pub(crate) min_lane: &'static str,
    pub(crate) incidents: usize,
}

pub(crate) struct CellFact {
    pub(crate) feature: String,
    pub(crate) lane: String,
    pub(crate) files: Vec<String>,
}

pub(crate) struct Recorded {
    pub(crate) fix_first: bool,
    pub(crate) review_p1: bool,
    pub(crate) revert: bool,
    pub(crate) closes: bool,
}

pub(crate) struct Inputs {
    pub(crate) rows: Vec<PolicyRow>,
    pub(crate) cells: Vec<CellFact>,
    pub(crate) closes: BTreeMap<String, Stamp>,
    pub(crate) incidents: Vec<Incident>,
    pub(crate) recorded: Recorded,
    pub(crate) loosen_after: usize,
    pub(crate) window_days: i64,
}

pub(crate) struct SourceStatus {
    pub(crate) name: &'static str,
    pub(crate) count: Option<usize>,
}

pub(crate) struct Ladder {
    pub(crate) rows: Vec<RowReport>,
    pub(crate) adds: Vec<AddProposal>,
    pub(crate) sources: Vec<SourceStatus>,
    pub(crate) loosen_after: usize,
    pub(crate) window_days: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Summary {
    pub(crate) tighten: usize,
    pub(crate) add: usize,
    pub(crate) loosen: usize,
}

impl Ladder {
    pub(crate) fn summary(&self) -> Summary {
        let count = |f: fn(&Verdict) -> bool| self.rows.iter().filter(|r| f(&r.verdict)).count();
        Summary {
            tighten: count(|v| matches!(v, Verdict::Tighten { .. })),
            add: self.adds.len(),
            loosen: count(|v| matches!(v, Verdict::Loosen { .. })),
        }
    }
}

fn rank(lane: &str) -> u8 {
    rigor_lane_rank(lane).unwrap_or(0)
}

fn lane_at(rank: u8) -> &'static str {
    match rank {
        0 => "docs",
        1 => "tiny",
        2 => "small",
        3 => "standard",
        _ => "high-risk",
    }
}

fn glob_hits(glob: &str, path: &str) -> bool {
    let chars: Vec<char> = path.chars().collect();
    glob_match(&glob_tokens(glob), &chars)
}

fn add_glob(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((parent, _)) if !parent.is_empty() => format!("{parent}/**"),
        _ => path.to_string(),
    }
}

fn hit_lane_rank(cells: &[CellFact], incident: &Incident, path: &str) -> u8 {
    cells
        .iter()
        .filter(|c| {
            incident.feature.as_deref() == Some(c.feature.as_str())
                || c.files.iter().any(|f| normalize_cell_path(f) == path)
        })
        .map(|c| rank(&c.lane))
        .max()
        .unwrap_or(0)
}

fn verdict_for(row: &PolicyRow, incidents: &[Incident], clean: usize, needed: usize) -> Verdict {
    let current = rank(&row.min_lane);
    if !incidents.is_empty() {
        return Verdict::Tighten { to_lane: lane_at((current + 1).min(TOP_RANK)) };
    }
    if clean == 0 {
        return Verdict::NotMeasurable;
    }
    if row.permanent || clean < needed {
        return Verdict::Hold { clean, needed };
    }
    Verdict::Loosen { to_lane: (current > 1).then(|| lane_at(current - 1)) }
}

pub(crate) fn build(inputs: &Inputs, now: Stamp) -> Ladder {
    let window_start = now - Duration::days(inputs.window_days);
    let live: Vec<&Incident> = inputs.incidents.iter().filter(|i| i.at >= window_start).collect();
    let epoch = DateTime::<Utc>::UNIX_EPOCH;

    let rows = inputs
        .rows
        .iter()
        .filter(|r| r.repo)
        .map(|row| {
            let since = row.since.unwrap_or(epoch);
            let incidents: Vec<Incident> = live
                .iter()
                .filter(|i| i.at >= since && i.paths.iter().any(|p| glob_hits(&row.glob, p)))
                .map(|i| (*i).clone())
                .collect();
            let clean = inputs
                .closes
                .iter()
                .filter(|(feature, closed)| {
                    **closed >= since
                        && inputs.cells.iter().any(|c| {
                            c.feature == **feature && c.files.iter().any(|f| glob_hits(&row.glob, &normalize_cell_path(f)))
                        })
                })
                .count();
            let verdict = verdict_for(row, &incidents, clean, inputs.loosen_after);
            RowReport {
                row: PolicyRow {
                    glob: row.glob.clone(),
                    min_lane: row.min_lane.clone(),
                    since: row.since,
                    reason: row.reason.clone(),
                    permanent: row.permanent,
                    repo: row.repo,
                },
                verdict,
                clean_runs: clean,
                incidents,
            }
        })
        .collect();

    let mut proposals: BTreeMap<String, (u8, BTreeSet<usize>)> = BTreeMap::new();
    for (index, incident) in live.iter().enumerate() {
        for raw in &incident.paths {
            let path = normalize_cell_path(raw);
            if path.is_empty() || inputs.rows.iter().any(|r| glob_hits(&r.glob, &path)) {
                continue;
            }
            let lane = (hit_lane_rank(&inputs.cells, incident, &path) + 1).clamp(SMALL_RANK, TOP_RANK);
            let entry = proposals.entry(add_glob(&path)).or_insert((0, BTreeSet::new()));
            entry.0 = entry.0.max(lane);
            entry.1.insert(index);
        }
    }
    let adds = proposals
        .into_iter()
        .map(|(glob, (lane, seen))| AddProposal { glob, min_lane: lane_at(lane), incidents: seen.len() })
        .collect();

    let count = |source: IncidentSource| live.iter().filter(|i| i.source == source).count();
    let status = |name: &'static str, recorded: bool, count: usize| SourceStatus {
        name,
        count: recorded.then_some(count),
    };
    let sources = vec![
        status("fix-first cells", inputs.recorded.fix_first, count(IncidentSource::FixFirst)),
        status("review P1 findings", inputs.recorded.review_p1, count(IncidentSource::ReviewP1)),
        status("revert commits", inputs.recorded.revert, count(IncidentSource::Revert)),
        status("closed features", inputs.recorded.closes, inputs.closes.len()),
    ];

    Ladder { rows, adds, sources, loosen_after: inputs.loosen_after, window_days: inputs.window_days }
}

fn parse_stamp(s: &str) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension().is_some_and(|x| x == "json")
                && !p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'))
        })
        .collect();
    files.sort();
    files
}

fn read_object(path: &Path) -> Option<serde_json::Map<String, Value>> {
    match serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn cell_paths(bee: &Path) -> Vec<PathBuf> {
    let cells = bee.join("cells");
    let mut files = json_files(&cells);
    let mut archived: Vec<PathBuf> = std::fs::read_dir(cells.join("archive"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    archived.sort();
    for dir in archived {
        files.extend(json_files(&dir));
    }
    files
}

fn string_of<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn read_cells(bee: &Path) -> (Vec<CellFact>, Vec<Incident>) {
    let mut lane_created: BTreeMap<String, Stamp> = BTreeMap::new();
    for path in json_files(&bee.join("lanes")) {
        let Some(lane) = read_object(&path) else { continue };
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let name = string_of(&lane, "feature").map(str::to_string).unwrap_or(stem);
        if let Some(at) = string_of(&lane, "created_at").and_then(parse_stamp) {
            lane_created.insert(name, at);
        }
    }
    let mut facts = Vec::new();
    let mut incidents = Vec::new();
    for path in cell_paths(bee) {
        let Some(cell) = read_object(&path) else { continue };
        let files: Vec<String> = match cell.get("files") {
            Some(Value::Array(items)) => items.iter().filter_map(Value::as_str).map(str::to_string).collect(),
            _ => Vec::new(),
        };
        let feature = string_of(&cell, "feature").unwrap_or_default().to_string();
        facts.push(CellFact {
            feature: feature.clone(),
            lane: string_of(&cell, "lane").unwrap_or_default().to_string(),
            files: files.clone(),
        });
        let Some(fixed) = string_of(&cell, "fixes_feature") else { continue };
        let capped = cell
            .get("trace")
            .and_then(Value::as_object)
            .and_then(|t| string_of(t, "capped_at"))
            .and_then(parse_stamp);
        let Some(at) = capped.or_else(|| lane_created.get(&feature).copied()) else { continue };
        incidents.push(Incident {
            source: IncidentSource::FixFirst,
            at,
            paths: files,
            reference: string_of(&cell, "id").unwrap_or_default().to_string(),
            feature: Some(fixed.to_string()),
        });
    }
    (facts, incidents)
}

fn p1_findings(findings: &[Value]) -> Vec<&Value> {
    let mut out = Vec::new();
    for entry in findings {
        if entry.get("severity").and_then(Value::as_str) == Some("P1") {
            out.push(entry);
        } else if let Some(Value::Array(nested)) = entry.get("findings") {
            out.extend(nested.iter().filter(|f| f.get("severity").and_then(Value::as_str) == Some("P1")));
        }
    }
    out
}

fn read_reviews(bee: &Path) -> Vec<Incident> {
    let mut incidents = Vec::new();
    for path in json_files(&bee.join("reviews")) {
        let Some(review) = read_object(&path) else { continue };
        let Some(at) = string_of(&review, "created_at").and_then(parse_stamp) else { continue };
        let Some(Value::Array(findings)) = review.get("findings") else { continue };
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        for (index, finding) in p1_findings(findings).into_iter().enumerate() {
            let Some(file) = finding.get("file").and_then(Value::as_str) else { continue };
            let file = file.split(':').next().unwrap_or_default();
            if file.trim().is_empty() {
                continue;
            }
            let id = finding.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| index.to_string());
            incidents.push(Incident {
                source: IncidentSource::ReviewP1,
                at,
                paths: vec![file.trim().to_string()],
                reference: format!("{stem}#{id}"),
                feature: None,
            });
        }
    }
    incidents
}

fn read_closes(bee: &Path) -> BTreeMap<String, Stamp> {
    json_files(&bee.join("usage"))
        .into_iter()
        .filter_map(|path| {
            let stem = path.file_stem().and_then(|s| s.to_str())?.to_string();
            let at = read_object(&path).and_then(|r| string_of(&r, "closed_at").and_then(parse_stamp))?;
            Some((stem, at))
        })
        .collect()
}

fn parse_reverts(log: &str) -> Vec<Incident> {
    log.split('\u{1e}')
        .filter_map(|record| {
            let (header, files) = record.split_once('\n').unwrap_or((record, ""));
            let mut parts = header.splitn(3, '\u{1f}');
            let (hash, at, subject) = (parts.next()?.trim(), parts.next()?, parts.next()?);
            if hash.is_empty() || !subject.starts_with("Revert") {
                return None;
            }
            let paths: Vec<String> =
                files.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            Some(Incident {
                source: IncidentSource::Revert,
                at: parse_stamp(at.trim())?,
                paths,
                reference: hash.chars().take(12).collect(),
                feature: None,
            })
        })
        .collect()
}

fn read_reverts(root: &Path, since: Stamp) -> Option<Vec<Incident>> {
    let out = Command::new("git")
        .args(["-c", "core.quotepath=false", "log", "--no-color", "--grep=^Revert"])
        .arg(format!("--since={}", since.format("%Y-%m-%dT%H:%M:%SZ")))
        .args(["--format=%x1e%H%x1f%cI%x1f%s", "--name-only"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(parse_reverts(&String::from_utf8_lossy(&out.stdout)))
}

fn read_inputs(root: &Path, now: Stamp) -> Inputs {
    let bee = root.join(".bee");
    let config = bstate::read_config_raw(root);
    let loosen_after = config
        .get("policy_loosen_after")
        .and_then(Value::as_u64)
        .filter(|n| *n > 0)
        .map(|n| n as usize)
        .unwrap_or(DEFAULT_LOOSEN_AFTER);
    let window_days = config
        .get("policy_window_days")
        .and_then(Value::as_i64)
        .filter(|n| *n > 0)
        .unwrap_or(DEFAULT_WINDOW_DAYS);
    let rows = floor_rows(root)
        .into_iter()
        .map(|r| PolicyRow {
            glob: r.glob,
            min_lane: r.min_lane,
            since: r.since.as_deref().and_then(parse_stamp),
            reason: r.reason,
            permanent: r.permanent,
            repo: r.source != BUILT_IN_SOURCE,
        })
        .collect();
    let (cells, mut incidents) = read_cells(&bee);
    incidents.extend(read_reviews(&bee));
    let reverts = read_reverts(root, now - Duration::days(window_days));
    let revert_recorded = reverts.is_some();
    incidents.extend(reverts.unwrap_or_default());
    Inputs {
        rows,
        cells,
        closes: read_closes(&bee),
        incidents,
        recorded: Recorded {
            fix_first: bee.join("cells").is_dir(),
            review_p1: bee.join("reviews").is_dir(),
            revert: revert_recorded,
            closes: bee.join("usage").is_dir(),
        },
        loosen_after,
        window_days,
    }
}

pub(crate) fn ladder(root: &Path, now: Stamp) -> Ladder {
    build(&read_inputs(root, now), now)
}

fn verdict_text(v: &Verdict) -> String {
    match v {
        Verdict::Tighten { to_lane } => format!("tighten to {to_lane}"),
        Verdict::Loosen { to_lane: Some(lane) } => format!("loosen to {lane}"),
        Verdict::Loosen { to_lane: None } => "loosen (remove row)".to_string(),
        Verdict::Hold { clean, needed } => format!("hold ({clean}/{needed} clean)"),
        Verdict::NotMeasurable => "not-measurable".to_string(),
    }
}

fn verdict_json(v: &Verdict) -> Value {
    match v {
        Verdict::Tighten { to_lane } => json!({"kind": "tighten", "to_lane": to_lane}),
        Verdict::Loosen { to_lane } => json!({"kind": "loosen", "to_lane": to_lane, "remove": to_lane.is_none()}),
        Verdict::Hold { clean, needed } => json!({"kind": "hold", "clean": clean, "needed": needed}),
        Verdict::NotMeasurable => json!({"kind": "not-measurable"}),
    }
}

fn incident_refs(incidents: &[Incident]) -> String {
    if incidents.is_empty() {
        return "none".to_string();
    }
    incidents
        .iter()
        .map(|i| format!("{}:{}", i.source.label(), i.reference))
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_text(l: &Ladder) -> String {
    let s = l.summary();
    let mut lines = vec![format!(
        "Policy ladder: {} tighten, {} add, {} loosen (window {} days, loosen after {} clean runs)",
        s.tighten, s.add, s.loosen, l.window_days, l.loosen_after
    )];
    if l.rows.is_empty() {
        lines.push("rows: none in .bee/config.json rigor_floor".to_string());
    }
    for r in &l.rows {
        lines.push(format!(
            "  {}  lane={}  verdict={}  clean runs={}  incidents={}",
            r.row.glob,
            r.row.min_lane,
            verdict_text(&r.verdict),
            r.clean_runs,
            incident_refs(&r.incidents)
        ));
    }
    if l.adds.is_empty() {
        lines.push("add proposals: none".to_string());
    } else {
        lines.push("add proposals:".to_string());
        for a in &l.adds {
            lines.push(format!("  {}  lane={}  incidents={}", a.glob, a.min_lane, a.incidents));
        }
    }
    lines.push("sources:".to_string());
    for src in &l.sources {
        match src.count {
            Some(n) => lines.push(format!("  {}: {n}", src.name)),
            None => lines.push(format!("  {}: not recorded", src.name)),
        }
    }
    lines.join("\n")
}

fn render_json(l: &Ladder) -> Value {
    let s = l.summary();
    json!({
        "summary": {"tighten": s.tighten, "add": s.add, "loosen": s.loosen},
        "window_days": l.window_days,
        "loosen_after": l.loosen_after,
        "rows": l.rows.iter().map(|r| json!({
            "glob": r.row.glob,
            "lane": r.row.min_lane,
            "permanent": r.row.permanent,
            "since": r.row.since.map(|t| t.to_rfc3339()),
            "reason": r.row.reason,
            "verdict": verdict_json(&r.verdict),
            "clean_runs": r.clean_runs,
            "incidents": r.incidents.iter().map(|i| json!({
                "source": i.source.label(),
                "at": i.at.to_rfc3339(),
                "paths": i.paths,
                "ref": i.reference,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "adds": l.adds.iter().map(|a| json!({
            "glob": a.glob,
            "min_lane": a.min_lane,
            "incidents": a.incidents,
        })).collect::<Vec<_>>(),
        "sources": l.sources.iter().map(|s| json!({
            "name": s.name,
            "recorded": s.count.is_some(),
            "incidents": s.count,
        })).collect::<Vec<_>>(),
    })
}

struct Opts {
    root: Option<PathBuf>,
    json: bool,
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut opts = Opts { root: None, json: false };
    let mut i = 0;
    while i < toks.len() {
        match toks[i] {
            "--json" => opts.json = true,
            "--root" => {
                i += 1;
                opts.root = Some(PathBuf::from(toks.get(i)?));
            }
            tok => opts.root = Some(PathBuf::from(tok.strip_prefix("--root=")?)),
        }
        i += 1;
    }
    Some(opts)
}

struct ApplyOpts {
    root: Option<PathBuf>,
    json: bool,
    tighten: bool,
    loosen: Option<String>,
    owner_said: Option<String>,
}

fn parse_apply(tokens: &[OsString]) -> Option<ApplyOpts> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let mut opts = ApplyOpts { root: None, json: false, tighten: false, loosen: None, owner_said: None };
    let mut i = 0;
    while i < toks.len() {
        match toks[i] {
            "--json" => opts.json = true,
            "--tighten" => opts.tighten = true,
            "--loosen" => {
                i += 1;
                opts.loosen = Some(toks.get(i)?.to_string());
            }
            "--owner-said" => {
                i += 1;
                opts.owner_said = Some(toks.get(i)?.to_string());
            }
            "--root" => {
                i += 1;
                opts.root = Some(PathBuf::from(toks.get(i)?));
            }
            tok => opts.root = Some(PathBuf::from(tok.strip_prefix("--root=")?)),
        }
        i += 1;
    }
    Some(opts)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "policy" {
        return None;
    }
    match args.get(1)?.to_str()? {
        "report" => Some(run_report(&parse(&args[2..])?, t0)),
        "apply" => Some(run_apply(&parse_apply(&args[2..])?, t0)),
        _ => None,
    }
}

fn store_root(root: &Option<PathBuf>, cmd: &str, json: bool, t0: Instant) -> Result<PathBuf, ExitCode> {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("bee {cmd}: {e}");
            return Err(ExitCode::FAILURE);
        }
    };
    let start = match root {
        Some(r) => cwd.join(r),
        None => cwd.clone(),
    };
    match resolve_store_root_worktree(&start) {
        RootsWt::Go(r) => Ok(r.main_root()),
        RootsWt::Unsupported(why) => Err(emit_unsupported_root(&cwd, cmd, json, t0, &why)),
        RootsWt::None => Err(emit_no_root_error(&cwd, cmd, json, t0)),
    }
}

fn run_report(opts: &Opts, t0: Instant) -> ExitCode {
    let root = match store_root(&opts.root, CMD, opts.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let report = ladder(&root, Utc::now());
    if opts.json {
        println!("{}", jsjson::stringify_pretty(&render_json(&report)));
    } else {
        println!("{}", render_text(&report));
    }
    ExitCode::SUCCESS
}

struct Refusal {
    reason: String,
    fix: String,
}

fn refuse(reason: impl Into<String>, fix: impl Into<String>) -> Refusal {
    Refusal { reason: reason.into(), fix: fix.into() }
}

struct Change {
    action: &'static str,
    glob: String,
    from: Option<String>,
    to: Option<String>,
    note: String,
}

fn stamp_text(now: Stamp) -> String {
    now.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn tracked_path(root: &Path) -> PathBuf {
    root.join(".bee").join("config.json")
}

fn read_tracked(root: &Path) -> Result<serde_json::Map<String, Value>, Refusal> {
    let path = tracked_path(root);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_json::Map::new()),
        Err(e) => return Err(refuse(format!("cannot read .bee/config.json: {e}"), "check the file permissions")),
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err(refuse(
            ".bee/config.json is not a JSON object",
            "repair .bee/config.json, then run the command again",
        )),
    }
}

fn floor_array(config: &mut serde_json::Map<String, Value>) -> Result<&mut Vec<Value>, Refusal> {
    let slot = config.entry("rigor_floor").or_insert_with(|| Value::Array(Vec::new()));
    match slot {
        Value::Array(rows) => Ok(rows),
        _ => Err(refuse(
            ".bee/config.json rigor_floor is not an array",
            "make rigor_floor an array of rows, then run the command again",
        )),
    }
}

fn write_tracked(root: &Path, config: serde_json::Map<String, Value>) -> Result<(), Refusal> {
    crate::fsutil::write_json_atomic(&tracked_path(root), &Value::Object(config))
        .map_err(|e| refuse(format!("cannot write .bee/config.json: {e}"), "check the file permissions"))
}

fn row_index(rows: &[Value], glob: &str) -> Option<usize> {
    rows.iter().position(|r| r.get("glob").and_then(Value::as_str).map(str::trim) == Some(glob))
}

fn audit_change(root: &Path, change: &Change) {
    let note = format!(
        "{} {} {} -> {}: {}",
        change.action,
        change.glob,
        change.from.as_deref().unwrap_or("-"),
        change.to.as_deref().unwrap_or("removed"),
        change.note
    );
    let state = bstate::read_state_brief(root);
    let idle = matches!(&state.phase, Value::String(p) if p == "idle" || p == "compounding-complete");
    let feature = match &state.feature {
        Value::String(f) if !idle && !f.trim().is_empty() => f.trim(),
        _ => "policy",
    };
    if let Err(e) = crate::audit::append(root, "policy", feature, None, &note, "policy apply", None) {
        eprintln!("warning: could not write the policy audit row: {e}");
    }
}

fn apply_tighten(root: &Path, now: Stamp) -> Result<Vec<Change>, Refusal> {
    let report = ladder(root, now);
    let mut config = read_tracked(root)?;
    let since = stamp_text(now);
    let mut changes = Vec::new();
    {
        let rows = floor_array(&mut config)?;
        for r in &report.rows {
            let Verdict::Tighten { to_lane } = r.verdict else { continue };
            let Some(index) = row_index(rows, &r.row.glob) else { continue };
            let Some(obj) = rows[index].as_object_mut() else { continue };
            let note = incident_refs(&r.incidents);
            obj.insert("min_lane".into(), json!(to_lane));
            obj.insert("since".into(), json!(since));
            obj.insert("reason".into(), json!(note));
            changes.push(Change {
                action: "tighten",
                glob: r.row.glob.clone(),
                from: Some(r.row.min_lane.clone()),
                to: Some(to_lane.to_string()),
                note,
            });
        }
        for a in &report.adds {
            if row_index(rows, &a.glob).is_some() {
                continue;
            }
            let note = format!("{} incident(s) on a path no row covered", a.incidents);
            rows.push(json!({"glob": a.glob, "min_lane": a.min_lane, "since": since, "reason": note}));
            changes.push(Change {
                action: "add",
                glob: a.glob.clone(),
                from: None,
                to: Some(a.min_lane.to_string()),
                note,
            });
        }
    }
    if changes.is_empty() {
        return Ok(changes);
    }
    write_tracked(root, config)?;
    for change in &changes {
        audit_change(root, change);
    }
    Ok(changes)
}

fn apply_loosen(root: &Path, glob: &str, said: &str, now: Stamp) -> Result<Change, Refusal> {
    let said = said.trim();
    if said.is_empty() {
        return Err(refuse(
            "--owner-said is blank: only the owner can loosen a row",
            "ask the owner, then pass their words: bee policy apply --loosen <glob> --owner-said \"<owner words>\"",
        ));
    }
    let report = ladder(root, now);
    let Some(found) = report.rows.iter().find(|r| r.row.glob == glob) else {
        let built_in = floor_rows(root).iter().any(|r| r.glob == glob && r.source == BUILT_IN_SOURCE);
        if built_in {
            return Err(refuse(
                format!("{glob} is a built-in row and never loosens"),
                "leave the built-in row as it is",
            ));
        }
        return Err(refuse(
            format!("no repo row has the glob {glob}"),
            "run `bee policy report` and copy the glob of a row whose verdict is loosen",
        ));
    };
    if found.row.permanent {
        return Err(refuse(
            format!("{glob} is a permanent row and never loosens"),
            "leave the row as it is, or remove its permanent and owner_first fields by hand",
        ));
    }
    let Verdict::Loosen { to_lane } = found.verdict else {
        return Err(refuse(
            format!("{glob} has the verdict {}, not loosen", verdict_text(&found.verdict)),
            "run `bee policy report`, and loosen a row only when its verdict is loosen",
        ));
    };
    let mut config = read_tracked(root)?;
    let since = stamp_text(now);
    let note = format!("owner said: {said}");
    {
        let rows = floor_array(&mut config)?;
        let Some(index) = row_index(rows, glob) else {
            return Err(refuse(
                format!("{glob} is not in the tracked .bee/config.json"),
                "edit the layer that holds the row (.bee/team.json or .bee/config.local.json) by hand",
            ));
        };
        match to_lane {
            Some(lane) => {
                if let Some(obj) = rows[index].as_object_mut() {
                    obj.insert("min_lane".into(), json!(lane));
                    obj.insert("since".into(), json!(since));
                    obj.insert("reason".into(), json!(note));
                }
            }
            None => {
                rows.remove(index);
            }
        }
    }
    write_tracked(root, config)?;
    let change = Change {
        action: "loosen",
        glob: glob.to_string(),
        from: Some(found.row.min_lane.clone()),
        to: to_lane.map(str::to_string),
        note,
    };
    let decision = format!(
        "Policy row {glob} loosened from {} to {} on the owner's word: \"{said}\".",
        found.row.min_lane,
        to_lane.unwrap_or("no row")
    );
    let logged = crate::verbs::decisions::do_log(
        root,
        crate::verbs::decisions::LogParams {
            decision,
            rationale: "bee policy apply --loosen: lowering rigor is the owner's gesture, so the owner's words are the record.".to_string(),
            alternatives: None,
            scope: "repo".to_string(),
            source: "user".to_string(),
            confidence_raw: None,
            tags: Some(vec!["policy".to_string()]),
            relation: Some("none".to_string()),
            trigger: None,
            feature: None,
            rejected: None,
        },
        15,
    );
    match logged {
        Ok(crate::verbs::reservations::Out::Emit(..)) => {}
        _ => {
            audit_change(root, &change);
            return Err(refuse(
                "the row is loosened and audited, but the decision was not logged",
                format!("run `bee decisions log` with the owner's words: {said}"),
            ));
        }
    }
    audit_change(root, &change);
    Ok(change)
}

fn change_json(c: &Change) -> Value {
    json!({"action": c.action, "glob": c.glob, "from": c.from, "to": c.to, "reason": c.note})
}

fn change_text(c: &Change) -> String {
    format!(
        "{} {}: {} -> {} ({})",
        c.action,
        c.glob,
        c.from.as_deref().unwrap_or("-"),
        c.to.as_deref().unwrap_or("removed"),
        c.note
    )
}

fn run_apply(opts: &ApplyOpts, t0: Instant) -> ExitCode {
    let cmd = "policy apply";
    let root = match store_root(&opts.root, cmd, opts.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let now = Utc::now();
    let result = match (opts.tighten, &opts.loosen) {
        (true, Some(_)) => Err(refuse(
            "--tighten and --loosen cannot run together",
            "run `bee policy apply --tighten` and `bee policy apply --loosen <glob> --owner-said \"<words>\"` as two commands",
        )),
        (false, None) => Err(refuse(
            "no step named",
            "pass --tighten, or --loosen <glob> --owner-said \"<owner words>\"",
        )),
        (true, None) => apply_tighten(&root, now),
        (false, Some(glob)) => apply_loosen(&root, glob, opts.owner_said.as_deref().unwrap_or(""), now).map(|c| vec![c]),
    };
    match result {
        Ok(changes) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&json!({"changes": changes.iter().map(change_json).collect::<Vec<_>>()})));
            } else if changes.is_empty() {
                println!("policy apply: no change");
            } else {
                for c in &changes {
                    println!("{}", change_text(c));
                }
            }
            ExitCode::SUCCESS
        }
        Err(r) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&json!({"error": r.reason, "fix": r.fix})));
            } else {
                eprintln!("bee {cmd}: {}. FIX: {}", r.reason, r.fix);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command as Proc;

    fn at(s: &str) -> Stamp {
        parse_stamp(s).unwrap()
    }

    fn now() -> Stamp {
        at("2026-12-10T12:00:00Z")
    }

    fn row(glob: &str, lane: &str, since: Option<&str>, permanent: bool) -> PolicyRow {
        PolicyRow {
            glob: glob.to_string(),
            min_lane: lane.to_string(),
            since: since.map(at),
            reason: None,
            permanent,
            repo: true,
        }
    }

    fn fix_first(when: &str, paths: &[&str], feature: &str) -> Incident {
        Incident {
            source: IncidentSource::FixFirst,
            at: at(when),
            paths: paths.iter().map(|p| p.to_string()).collect(),
            reference: "fx-1".to_string(),
            feature: Some(feature.to_string()),
        }
    }

    fn cell(feature: &str, lane: &str, files: &[&str]) -> CellFact {
        CellFact {
            feature: feature.to_string(),
            lane: lane.to_string(),
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    fn inputs(rows: Vec<PolicyRow>, cells: Vec<CellFact>, closes: &[(&str, &str)], incidents: Vec<Incident>) -> Inputs {
        Inputs {
            rows,
            cells,
            closes: closes.iter().map(|(f, t)| (f.to_string(), at(t))).collect(),
            incidents,
            recorded: Recorded { fix_first: true, review_p1: true, revert: true, closes: true },
            loosen_after: 10,
            window_days: 30,
        }
    }

    fn clean_features(n: usize, glob_file: &str) -> (Vec<CellFact>, Vec<(String, String)>) {
        let cells = (0..n).map(|i| cell(&format!("f{i}"), "standard", &[glob_file])).collect();
        let closes = (0..n).map(|i| (format!("f{i}"), "2026-12-01T00:00:00Z".to_string())).collect();
        (cells, closes)
    }

    fn with_clean(rows: Vec<PolicyRow>, n: usize, file: &str) -> Inputs {
        let (cells, closes) = clean_features(n, file);
        let pairs: Vec<(&str, &str)> = closes.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        inputs(rows, cells, &pairs, Vec::new())
    }

    fn write(root: &Path, rel: &str, body: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn store(config: Value) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), ".bee/config.json", &serde_json::to_string_pretty(&config).unwrap());
        dir
    }

    fn write_clean_store(root: &Path, n: usize, file: &str) {
        for i in 0..n {
            write(
                root,
                &format!(".bee/cells/c{i}.json"),
                &json!({"id": format!("c{i}"), "feature": format!("f{i}"), "lane": "standard", "files": [file]}).to_string(),
            );
            write(root, &format!(".bee/usage/f{i}.json"), &json!({"closed_at": "2026-12-01T00:00:00Z"}).to_string());
        }
    }

    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
        out
    }

    fn git(root: &Path, args: &[&str]) {
        let status = Proc::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(root)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn policy_ladder_fix_first_on_matching_path_after_since_tightens() {
        let l = build(
            &inputs(
                vec![row("src/api/**", "small", Some("2026-12-01T00:00:00Z"), false)],
                Vec::new(),
                &[],
                vec![fix_first("2026-12-05T00:00:00Z", &["src/api/a.rs"], "alpha")],
            ),
            now(),
        );
        assert_eq!(l.rows[0].verdict, Verdict::Tighten { to_lane: "standard" });
        assert_eq!(l.rows[0].incidents.len(), 1);
        assert_eq!(l.summary(), Summary { tighten: 1, add: 0, loosen: 0 });
    }

    #[test]
    fn policy_ladder_fix_first_exactly_at_since_tightens_capped_at_high_risk() {
        let l = build(
            &inputs(
                vec![row("src/api/**", "high-risk", Some("2026-12-05T00:00:00Z"), false)],
                Vec::new(),
                &[],
                vec![fix_first("2026-12-05T00:00:00Z", &["src/api/a.rs"], "alpha")],
            ),
            now(),
        );
        assert_eq!(l.rows[0].verdict, Verdict::Tighten { to_lane: "high-risk" });
    }

    #[test]
    fn policy_ladder_incident_before_since_is_ignored() {
        let l = build(
            &inputs(
                vec![row("src/api/**", "small", Some("2026-12-06T00:00:00Z"), false)],
                Vec::new(),
                &[],
                vec![fix_first("2026-12-05T00:00:00Z", &["src/api/a.rs"], "alpha")],
            ),
            now(),
        );
        assert!(l.rows[0].incidents.is_empty());
        assert_eq!(l.rows[0].verdict, Verdict::NotMeasurable);
        assert!(l.adds.is_empty());
    }

    #[test]
    fn policy_ladder_incident_outside_window_is_ignored() {
        let l = build(
            &inputs(
                vec![row("src/api/**", "small", None, false)],
                Vec::new(),
                &[],
                vec![
                    fix_first("2026-11-01T00:00:00Z", &["src/api/a.rs"], "alpha"),
                    fix_first("2026-11-01T00:00:00Z", &["lib/x/y.rs"], "alpha"),
                ],
            ),
            now(),
        );
        assert!(l.rows[0].incidents.is_empty());
        assert_ne!(l.rows[0].verdict, Verdict::Tighten { to_lane: "standard" });
        assert!(l.adds.is_empty());
        assert_eq!(l.sources[0].count, Some(0));
    }

    #[test]
    fn policy_ladder_loosens_at_threshold_with_no_incident() {
        let l = build(&with_clean(vec![row("src/api/**", "standard", None, false)], 10, "src/api/a.rs"), now());
        assert_eq!(l.rows[0].clean_runs, 10);
        assert_eq!(l.rows[0].verdict, Verdict::Loosen { to_lane: Some("small") });
        let tiny = build(&with_clean(vec![row("src/api/**", "tiny", None, false)], 10, "src/api/a.rs"), now());
        assert_eq!(tiny.rows[0].verdict, Verdict::Loosen { to_lane: None });
    }

    #[test]
    fn policy_ladder_clean_runs_count_only_closes_at_or_after_since_on_matching_files() {
        let mut i = with_clean(vec![row("src/api/**", "standard", Some("2026-12-02T00:00:00Z"), false)], 10, "src/api/a.rs");
        i.cells.push(cell("other", "standard", &["docs/x.md"]));
        i.closes.insert("other".to_string(), at("2026-12-05T00:00:00Z"));
        let l = build(&i, now());
        assert_eq!(l.rows[0].clean_runs, 0);
        assert_eq!(l.rows[0].verdict, Verdict::NotMeasurable);
    }

    #[test]
    fn policy_ladder_holds_below_threshold() {
        let l = build(&with_clean(vec![row("src/api/**", "standard", None, false)], 9, "src/api/a.rs"), now());
        assert_eq!(l.rows[0].verdict, Verdict::Hold { clean: 9, needed: 10 });
        assert_eq!(l.summary().loosen, 0);
    }

    #[test]
    fn policy_ladder_not_measurable_without_closed_feature() {
        let mut i = with_clean(vec![row("src/api/**", "standard", None, false)], 3, "src/api/a.rs");
        i.closes.clear();
        let l = build(&i, now());
        assert_eq!(l.rows[0].clean_runs, 0);
        assert_eq!(l.rows[0].verdict, Verdict::NotMeasurable);
    }

    #[test]
    fn policy_ladder_permanent_row_never_loosens() {
        let l = build(&with_clean(vec![row("src/api/**", "standard", None, true)], 25, "src/api/a.rs"), now());
        assert_eq!(l.rows[0].verdict, Verdict::Hold { clean: 25, needed: 10 });
    }

    #[test]
    fn policy_ladder_owner_first_row_never_loosens() {
        let dir = store(json!({"rigor_floor": [
            {"glob": "src/api/**", "min_lane": "standard", "owner_first": true},
            {"glob": "src/pay/**", "min_lane": "standard", "permanent": true}
        ]}));
        write_clean_store(dir.path(), 12, "src/api/a.rs");
        for i in 0..12 {
            write(
                dir.path(),
                &format!(".bee/cells/p{i}.json"),
                &json!({"id": format!("p{i}"), "feature": format!("f{i}"), "lane": "standard", "files": ["src/pay/b.rs"]}).to_string(),
            );
        }
        let l = ladder(dir.path(), now());
        assert_eq!(l.rows.len(), 2);
        for r in &l.rows {
            assert!(r.row.permanent, "{}", r.row.glob);
            assert_eq!(r.clean_runs, 12);
            assert_eq!(r.verdict, Verdict::Hold { clean: 12, needed: 10 });
        }
    }

    #[test]
    fn policy_ladder_built_in_rows_never_get_a_lowering_verdict() {
        let dir = store(json!({}));
        write_clean_store(dir.path(), 12, ".github/workflows/release.yml");
        let l = ladder(dir.path(), now());
        assert!(l.rows.is_empty());
        assert_eq!(l.summary().loosen, 0);
        let mut i = with_clean(vec![row(".github/workflows/release*", "standard", None, true)], 12, ".github/workflows/release.yml");
        i.rows[0].repo = false;
        let built = build(&i, now());
        assert!(built.rows.iter().all(|r| !matches!(r.verdict, Verdict::Loosen { .. })));
    }

    #[test]
    fn policy_ladder_review_p1_flat_and_nested_read_p2_ignored() {
        let dir = store(json!({"rigor_floor": [{"glob": "src/**", "min_lane": "small"}]}));
        write(
            dir.path(),
            ".bee/reviews/r1.json",
            &json!({
                "created_at": "2026-12-05T00:00:00Z",
                "findings": [
                    {"id": "flat", "severity": "P1", "file": "src/flat.rs:12"},
                    {"id": "low", "severity": "P2", "file": "src/p2.rs:3"},
                    {"findings": [
                        {"id": "deep", "severity": "P1", "file": "src/nested.rs:4"},
                        {"id": "deep2", "severity": "P2", "file": "src/nested2.rs"}
                    ]}
                ]
            })
            .to_string(),
        );
        let incidents = read_reviews(&dir.path().join(".bee"));
        let paths: Vec<&str> = incidents.iter().map(|i| i.paths[0].as_str()).collect();
        assert_eq!(paths, vec!["src/flat.rs", "src/nested.rs"]);
        assert!(incidents.iter().all(|i| i.source == IncidentSource::ReviewP1 && i.at == at("2026-12-05T00:00:00Z")));
        let l = ladder(dir.path(), now());
        assert_eq!(l.rows[0].incidents.len(), 2);
        assert_eq!(l.rows[0].verdict, Verdict::Tighten { to_lane: "standard" });
    }

    #[test]
    fn policy_ladder_revert_commit_in_temp_repo_is_an_incident() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        git(root, &["init", "-q"]);
        write(root, "src/core/lib.rs", "one\n");
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "-m", "Add core"]);
        write(root, "src/core/lib.rs", "two\n");
        git(root, &["commit", "-q", "-am", "Change core"]);
        git(root, &["revert", "--no-edit", "HEAD"]);
        let reverts = read_reverts(root, Utc::now() - Duration::days(1)).unwrap();
        assert_eq!(reverts.len(), 1);
        assert!(reverts[0].source == IncidentSource::Revert);
        assert_eq!(reverts[0].paths, vec!["src/core/lib.rs".to_string()]);
        let l = ladder(root, Utc::now());
        assert_eq!(l.adds, vec![AddProposal { glob: "src/core/**".to_string(), min_lane: "small", incidents: 1 }]);
        let revert = l.sources.iter().find(|s| s.name == "revert commits").unwrap();
        assert_eq!(revert.count, Some(1));
    }

    #[test]
    fn policy_ladder_add_glob_is_parent_dir_and_root_file_is_its_own() {
        let l = build(
            &inputs(
                Vec::new(),
                Vec::new(),
                &[],
                vec![
                    fix_first("2026-12-05T00:00:00Z", &["src/b/y.rs", "src/b/z.rs"], "alpha"),
                    fix_first("2026-12-06T00:00:00Z", &["Makefile"], "beta"),
                ],
            ),
            now(),
        );
        let globs: Vec<(&str, usize)> = l.adds.iter().map(|a| (a.glob.as_str(), a.incidents)).collect();
        assert_eq!(globs, vec![("Makefile", 1), ("src/b/**", 1)]);
        assert_eq!(add_glob("a/b/c.rs"), "a/b/**");
        assert_eq!(add_glob("README.md"), "README.md");
    }

    #[test]
    fn policy_ladder_add_lane_one_above_hit_feature_lane_at_least_small() {
        let l = build(
            &inputs(
                vec![row("src/covered/**", "small", None, false)],
                vec![cell("alpha", "standard", &["src/a/x.rs"]), cell("beta", "tiny", &["lib/q.rs"])],
                &[],
                vec![
                    fix_first("2026-12-05T00:00:00Z", &["src/b/y.rs", "src/covered/k.rs"], "alpha"),
                    fix_first("2026-12-05T00:00:00Z", &["lib/r.rs"], "beta"),
                ],
            ),
            now(),
        );
        assert_eq!(
            l.adds,
            vec![
                AddProposal { glob: "lib/**".to_string(), min_lane: "small", incidents: 1 },
                AddProposal { glob: "src/b/**".to_string(), min_lane: "high-risk", incidents: 1 },
            ]
        );
    }

    #[test]
    fn policy_ladder_missing_reviews_dir_prints_not_recorded() {
        let dir = store(json!({}));
        std::fs::create_dir_all(dir.path().join(".bee/cells")).unwrap();
        let text = render_text(&ladder(dir.path(), now()));
        assert!(text.contains("review P1 findings: not recorded"), "{text}");
        assert!(text.contains("fix-first cells: 0"), "{text}");
        assert!(text.contains("closed features: not recorded"), "{text}");
        let json = render_json(&ladder(dir.path(), now()));
        let review = json["sources"].as_array().unwrap().iter().find(|s| s["name"] == "review P1 findings").unwrap();
        assert_eq!(review["recorded"], json!(false));
    }

    #[test]
    fn policy_ladder_report_json_writes_nothing() {
        let dir = store(json!({"rigor_floor": [{"glob": "src/**", "min_lane": "small"}]}));
        write(dir.path(), ".bee/onboarding.json", "{}");
        write_clean_store(dir.path(), 3, "src/a.rs");
        write(
            dir.path(),
            ".bee/reviews/r.json",
            &json!({"created_at": "2026-12-05T00:00:00Z", "findings": [{"severity": "P1", "file": "lib/x.rs:1"}]}).to_string(),
        );
        let before = snapshot(dir.path());
        let args: Vec<OsString> = ["policy", "report", "--json", "--root"]
            .iter()
            .map(OsString::from)
            .chain([dir.path().as_os_str().to_os_string()])
            .collect();
        let code = try_native(&args, Instant::now());
        assert_eq!(code, Some(ExitCode::SUCCESS));
        assert_eq!(snapshot(dir.path()), before);
    }

    fn cli_store(config: Value) -> tempfile::TempDir {
        let dir = store(config);
        write(dir.path(), ".bee/onboarding.json", "{}");
        dir
    }

    fn fix_first_store(config: Value) -> tempfile::TempDir {
        let dir = cli_store(config);
        write(
            dir.path(),
            ".bee/cells/fx-1.json",
            &json!({
                "id": "fx-1",
                "feature": "fix-alpha",
                "lane": "standard",
                "fixes_feature": "alpha",
                "files": ["src/api/a.rs", "lib/q/r.rs"],
                "trace": {"capped_at": "2026-12-05T00:00:00Z"}
            })
            .to_string(),
        );
        dir
    }

    fn tracked(root: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(tracked_path(root)).unwrap()).unwrap()
    }

    fn floor_row<'a>(config: &'a Value, glob: &str) -> Option<&'a Value> {
        config["rigor_floor"].as_array().unwrap().iter().find(|r| r["glob"] == glob)
    }

    fn policy_audit_rows(root: &Path) -> Vec<Value> {
        crate::audit::rows(root, Some("policy"), None)
    }

    fn run(root: &Path, extra: &[&str]) -> Option<ExitCode> {
        let args: Vec<OsString> = ["policy", "apply"]
            .iter()
            .chain(extra.iter())
            .map(OsString::from)
            .chain([OsString::from("--root"), root.as_os_str().to_os_string()])
            .collect();
        try_native(&args, Instant::now())
    }

    fn loosen_refused_writes_nothing(dir: &tempfile::TempDir, glob: &str, said: &str, needle: &str) {
        let before = snapshot(dir.path());
        let Err(r) = apply_loosen(dir.path(), glob, said, now()) else { panic!("{glob} loosened") };
        assert!(r.reason.contains(needle), "{}", r.reason);
        assert!(!r.fix.is_empty());
        assert_eq!(snapshot(dir.path()), before);
    }

    fn loosen_ready(lane: &str, clean: usize) -> tempfile::TempDir {
        let dir = cli_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": lane}]}));
        write_clean_store(dir.path(), clean, "src/api/a.rs");
        dir
    }

    #[test]
    fn policy_apply_tighten_raises_one_rank_and_sets_since_and_reason() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        let changes = apply_tighten(dir.path(), now()).ok().unwrap();
        assert!(changes.iter().any(|c| c.action == "tighten" && c.glob == "src/api/**"));
        let config = tracked(dir.path());
        let row = floor_row(&config, "src/api/**").unwrap();
        assert_eq!(row["min_lane"], json!("standard"));
        assert_eq!(row["since"], json!("2026-12-10T12:00:00Z"));
        assert!(row["reason"].as_str().unwrap().contains("fx-1"), "{row}");
    }

    #[test]
    fn policy_apply_tighten_add_appends_a_row() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        apply_tighten(dir.path(), now()).ok().unwrap();
        let config = tracked(dir.path());
        let rows = config["rigor_floor"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["glob"], json!("src/api/**"));
        assert_eq!(rows[1]["glob"], json!("lib/q/**"));
        assert_eq!(rows[1]["min_lane"], json!("high-risk"));
        assert_eq!(rows[1]["since"], json!("2026-12-10T12:00:00Z"));
        assert!(rows[1]["reason"].as_str().is_some_and(|r| !r.is_empty()));
    }

    #[test]
    fn policy_apply_tighten_second_run_is_a_no_op() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        assert_eq!(apply_tighten(dir.path(), now()).ok().unwrap().len(), 2);
        let config = std::fs::read(tracked_path(dir.path())).unwrap();
        let audits = policy_audit_rows(dir.path()).len();
        let before = snapshot(dir.path());
        assert!(apply_tighten(dir.path(), now()).ok().unwrap().is_empty());
        assert_eq!(std::fs::read(tracked_path(dir.path())).unwrap(), config);
        assert_eq!(policy_audit_rows(dir.path()).len(), audits);
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn policy_apply_tighten_keeps_other_config_keys_and_rows() {
        let dir = fix_first_store(json!({
            "policy_loosen_after": 7,
            "guards": {"secrets": true},
            "rigor_floor": [
                {"glob": "docs/**", "min_lane": "tiny", "flags": ["x"]},
                {"glob": "src/api/**", "min_lane": "small", "flags": ["keep"]}
            ]
        }));
        apply_tighten(dir.path(), now()).ok().unwrap();
        let config = tracked(dir.path());
        assert_eq!(config["policy_loosen_after"], json!(7));
        assert_eq!(config["guards"], json!({"secrets": true}));
        assert_eq!(floor_row(&config, "docs/**").unwrap(), &json!({"glob": "docs/**", "min_lane": "tiny", "flags": ["x"]}));
        assert_eq!(floor_row(&config, "src/api/**").unwrap()["flags"], json!(["keep"]));
    }

    #[test]
    fn policy_apply_tighten_writes_a_policy_audit_row_per_change() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        assert!(policy_audit_rows(dir.path()).is_empty());
        apply_tighten(dir.path(), now()).ok().unwrap();
        let rows = policy_audit_rows(dir.path());
        assert_eq!(rows.len(), 2);
        let notes: Vec<&str> = rows.iter().map(|r| r["note"].as_str().unwrap()).collect();
        assert!(notes.iter().any(|n| n.starts_with("tighten src/api/** small -> standard")), "{notes:?}");
        assert!(notes.iter().any(|n| n.starts_with("add lib/q/** - -> high-risk")), "{notes:?}");
    }

    #[test]
    fn policy_apply_loosen_refuses_without_owner_said() {
        let dir = loosen_ready("standard", 10);
        let before = snapshot(dir.path());
        assert_eq!(run(dir.path(), &["--loosen", "src/api/**"]), Some(ExitCode::FAILURE));
        assert_eq!(snapshot(dir.path()), before);
        loosen_refused_writes_nothing(&dir, "src/api/**", "", "--owner-said");
    }

    #[test]
    fn policy_apply_loosen_refuses_blank_owner_words() {
        let dir = loosen_ready("standard", 10);
        loosen_refused_writes_nothing(&dir, "src/api/**", "   \t ", "--owner-said is blank");
        let before = snapshot(dir.path());
        assert_eq!(run(dir.path(), &["--loosen", "src/api/**", "--owner-said", "  "]), Some(ExitCode::FAILURE));
        assert_eq!(snapshot(dir.path()), before);
    }

    #[test]
    fn policy_apply_loosen_refuses_a_permanent_row() {
        let dir = store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "standard", "permanent": true}]}));
        write_clean_store(dir.path(), 12, "src/api/a.rs");
        loosen_refused_writes_nothing(&dir, "src/api/**", "go ahead", "permanent");
    }

    #[test]
    fn policy_apply_loosen_refuses_an_owner_first_row() {
        let dir = store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "standard", "owner_first": true}]}));
        write_clean_store(dir.path(), 12, "src/api/a.rs");
        loosen_refused_writes_nothing(&dir, "src/api/**", "go ahead", "never loosens");
    }

    #[test]
    fn policy_apply_loosen_refuses_a_built_in_row() {
        let dir = store(json!({}));
        write_clean_store(dir.path(), 12, ".github/workflows/release.yml");
        loosen_refused_writes_nothing(&dir, ".github/workflows/release*", "go ahead", "built-in");
    }

    #[test]
    fn policy_apply_loosen_refuses_a_hold_verdict() {
        let dir = loosen_ready("standard", 9);
        loosen_refused_writes_nothing(&dir, "src/api/**", "go ahead", "not loosen");
    }

    #[test]
    fn policy_apply_loosen_lowers_one_rank_with_owner_words() {
        let dir = loosen_ready("standard", 10);
        let change = apply_loosen(dir.path(), "src/api/**", "lower it", now()).ok().unwrap();
        assert_eq!((change.from.as_deref(), change.to.as_deref()), (Some("standard"), Some("small")));
        let config = tracked(dir.path());
        let row = floor_row(&config, "src/api/**").unwrap();
        assert_eq!(row["min_lane"], json!("small"));
        assert_eq!(row["since"], json!("2026-12-10T12:00:00Z"));
        assert_eq!(row["reason"], json!("owner said: lower it"));
        assert_eq!(policy_audit_rows(dir.path()).len(), 1);
    }

    #[test]
    fn policy_apply_loosen_at_tiny_removes_the_row() {
        let dir = store(json!({"rigor_floor": [
            {"glob": "docs/**", "min_lane": "small"},
            {"glob": "src/api/**", "min_lane": "tiny"}
        ]}));
        write_clean_store(dir.path(), 10, "src/api/a.rs");
        let change = apply_loosen(dir.path(), "src/api/**", "drop it", now()).ok().unwrap();
        assert_eq!(change.to, None);
        let config = tracked(dir.path());
        assert!(floor_row(&config, "src/api/**").is_none());
        assert_eq!(config["rigor_floor"], json!([{"glob": "docs/**", "min_lane": "small"}]));
    }

    #[test]
    fn policy_apply_loosen_logs_a_decision_with_the_owner_words() {
        let dir = loosen_ready("standard", 10);
        let words = "ten clean runs, lower the api floor";
        apply_loosen(dir.path(), "src/api/**", words, now()).ok().unwrap();
        let log = std::fs::read_to_string(dir.path().join(".bee/decisions.jsonl")).unwrap();
        let rows: Vec<Value> = log.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(rows.len(), 1);
        assert!(rows[0]["decision"].as_str().unwrap().contains(words), "{}", rows[0]);
        let audits = policy_audit_rows(dir.path());
        assert_eq!(audits.len(), 1);
        assert!(audits[0]["note"].as_str().unwrap().contains(words));
    }

    #[test]
    fn policy_apply_tighten_with_loosen_refuses_and_writes_nothing() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        let before = snapshot(dir.path());
        let code = run(dir.path(), &["--tighten", "--loosen", "src/api/**", "--owner-said", "yes"]);
        assert_eq!(code, Some(ExitCode::FAILURE));
        assert_eq!(snapshot(dir.path()), before);
        assert_eq!(run(dir.path(), &["--tighten"]), Some(ExitCode::SUCCESS));
        assert_eq!(floor_row(&tracked(dir.path()), "src/api/**").unwrap()["min_lane"], json!("standard"));
    }

    #[test]
    fn policy_apply_gate_bypass_total_does_not_skip_owner_said() {
        let dir = cli_store(json!({"gate_bypass": "total", "rigor_floor": [{"glob": "src/api/**", "min_lane": "standard"}]}));
        write_clean_store(dir.path(), 10, "src/api/a.rs");
        assert_eq!(crate::state::read_config_raw(dir.path()).get("gate_bypass"), Some(&json!("total")));
        let before = snapshot(dir.path());
        assert_eq!(run(dir.path(), &["--loosen", "src/api/**"]), Some(ExitCode::FAILURE));
        assert_eq!(run(dir.path(), &["--loosen", "src/api/**", "--owner-said", ""]), Some(ExitCode::FAILURE));
        assert_eq!(snapshot(dir.path()), before);
        assert_eq!(run(dir.path(), &["--loosen", "src/api/**", "--owner-said", "yes"]), Some(ExitCode::SUCCESS));
        assert_eq!(floor_row(&tracked(dir.path()), "src/api/**").unwrap()["min_lane"], json!("small"));
    }

    fn tighten_audit_features(dir: &tempfile::TempDir) -> Vec<Value> {
        assert_eq!(run(dir.path(), &["--tighten"]), Some(ExitCode::SUCCESS));
        assert_eq!(floor_row(&tracked(dir.path()), "src/api/**").unwrap()["min_lane"], json!("standard"));
        let rows = policy_audit_rows(dir.path());
        assert_eq!(rows.len(), 2);
        rows.iter().map(|r| r["feature"].clone()).collect()
    }

    #[test]
    fn policy_audit_feature_names_the_active_feature() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        write(dir.path(), ".bee/state.json", &json!({"phase": "executing", "feature": "orbit-sync"}).to_string());
        assert_eq!(tighten_audit_features(&dir), vec![json!("orbit-sync"); 2]);
    }

    #[test]
    fn policy_audit_feature_is_policy_without_an_active_feature() {
        let dir = fix_first_store(json!({"rigor_floor": [{"glob": "src/api/**", "min_lane": "small"}]}));
        write(dir.path(), ".bee/state.json", &json!({"phase": "idle", "feature": null}).to_string());
        assert_eq!(tighten_audit_features(&dir), vec![json!("policy"); 2]);
    }
}
