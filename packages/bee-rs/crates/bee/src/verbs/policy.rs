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

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "policy" || args.get(1)?.to_str()? != "report" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run_report(&opts, t0))
}

fn run_report(opts: &Opts, t0: Instant) -> ExitCode {
    let cwd = match std::env::current_dir() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("bee {CMD}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let start = match &opts.root {
        Some(r) => cwd.join(r),
        None => cwd.clone(),
    };
    let roots = match resolve_store_root_worktree(&start) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why),
        RootsWt::None => return emit_no_root_error(&cwd, CMD, opts.json, t0),
    };
    let report = ladder(&roots.main_root(), Utc::now());
    if opts.json {
        println!("{}", jsjson::stringify_pretty(&render_json(&report)));
    } else {
        println!("{}", render_text(&report));
    }
    ExitCode::SUCCESS
}
