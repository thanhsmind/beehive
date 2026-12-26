use crate::errors::{matching_pattern, CriticalSignature, ErrorEvent, Source};
use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::report_outcomes::parse_since;
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report errors";
const DEFAULT_LIMIT: usize = 10;
const RECOVERY_WINDOW_MINUTES: i64 = 10;
const NONE_KEY: &str = "(none)";
const HOOK_CRASH_CODE: &str = "hook_crash";
const MODEL_GUARD_DENY_CODE: &str = "model_guard_deny";
const MODEL_GUARD: &str = "model-guard";
const SUPERVISOR_SURFACE: &str = "supervisor";
const STALL_CODE: &str = "stalled";
const STALL_SURFACE: &str = "herding job";

type Stamp = DateTime<Utc>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GroupBy {
    Fingerprint,
    Feature,
    Role,
    Source,
    Pattern,
    Origin,
}

impl GroupBy {
    fn parse(word: &str) -> Option<GroupBy> {
        match word {
            "fingerprint" => Some(GroupBy::Fingerprint),
            "feature" => Some(GroupBy::Feature),
            "role" => Some(GroupBy::Role),
            "source" => Some(GroupBy::Source),
            "pattern" => Some(GroupBy::Pattern),
            "origin" => Some(GroupBy::Origin),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            GroupBy::Fingerprint => "fingerprint",
            GroupBy::Feature => "feature",
            GroupBy::Role => "role",
            GroupBy::Source => "source",
            GroupBy::Pattern => "pattern",
            GroupBy::Origin => "origin",
        }
    }
}

#[derive(Debug)]
struct Opts {
    json: bool,
    since: Option<Stamp>,
    by: GroupBy,
    limit: usize,
}

fn flag_tokens(tokens: &[OsString]) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for token in tokens {
        let text = token.to_str()?;
        match text.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                out.push(flag.to_string());
                out.push(value.to_string());
            }
            _ => out.push(text.to_string()),
        }
    }
    Some(out)
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let toks = flag_tokens(tokens)?;
    let mut opts = Opts { json: false, since: None, by: GroupBy::Fingerprint, limit: DEFAULT_LIMIT };
    let mut i = 0;
    while i < toks.len() {
        match toks[i].as_str() {
            "--json" => opts.json = true,
            "--since" => {
                i += 1;
                opts.since = Some(parse_since(toks.get(i)?, Utc::now())?);
            }
            "--by" => {
                i += 1;
                opts.by = GroupBy::parse(toks.get(i)?)?;
            }
            "--limit" => {
                i += 1;
                opts.limit = toks.get(i)?.parse().ok().filter(|n| *n > 0)?;
            }
            _ => return None,
        }
        i += 1;
    }
    Some(opts)
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) at: Stamp,
    pub(crate) ts: String,
    pub(crate) source: String,
    pub(crate) code: String,
    pub(crate) surface: String,
    pub(crate) fingerprint: String,
    pub(crate) feature: Option<String>,
    pub(crate) role: Option<String>,
    pub(crate) session: Option<String>,
    pub(crate) cell: Option<String>,
    pub(crate) job: Option<String>,
    pub(crate) detail: Option<String>,
    pub(crate) pattern: Option<String>,
    pub(crate) id: Option<String>,
}

#[derive(Default, Debug)]
struct Group {
    key: String,
    count: usize,
    first: Option<(Stamp, String)>,
    last: Option<(Stamp, String)>,
    features: BTreeSet<String>,
    patterns: BTreeSet<String>,
    recovered: usize,
    source: String,
    code: String,
    surface: String,
    fingerprint: Option<String>,
}

#[derive(Default, Debug)]
struct Report {
    by: Option<GroupBy>,
    total: usize,
    group_count: usize,
    groups: Vec<Group>,
    unclassified: usize,
    refusals: usize,
    refusals_with_feature: usize,
}

type RecoveryIndex = HashMap<(String, String), Vec<Stamp>>;

fn text_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

fn parse_stamp(text: &str) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(text).ok().map(|d| d.with_timezone(&Utc))
}

fn json_lines(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter(Value::is_object)
}

fn from_event(event: ErrorEvent) -> Option<Row> {
    Some(Row {
        at: parse_stamp(&event.ts)?,
        ts: event.ts,
        source: event.source.as_str().to_string(),
        code: event.code,
        surface: event.surface,
        fingerprint: event.fingerprint,
        feature: event.feature,
        role: event.role,
        session: event.session,
        cell: event.cell,
        job: event.job,
        detail: event.detail,
        pattern: None,
        id: None,
    })
}

fn ledger_rows(text: &str) -> Vec<Row> {
    json_lines(text).filter_map(|v| ledger_row(&v)).collect()
}

fn ledger_row(v: &Value) -> Option<Row> {
    let ts = text_field(v, "ts")?;
    Some(Row {
        at: parse_stamp(&ts)?,
        ts,
        source: text_field(v, "source")?,
        code: text_field(v, "code")?,
        surface: text_field(v, "surface")?,
        fingerprint: text_field(v, "fingerprint")?,
        feature: text_field(v, "feature"),
        role: text_field(v, "role"),
        session: text_field(v, "session"),
        cell: text_field(v, "cell"),
        job: text_field(v, "job"),
        detail: text_field(v, "detail"),
        pattern: None,
        id: text_field(v, "id"),
    })
}

fn deduped_ledger_rows(text: &str) -> Vec<Row> {
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_bodies: BTreeSet<String> = BTreeSet::new();
    json_lines(text)
        .filter(|v| match text_field(v, "id") {
            Some(id) => seen_ids.insert(id),
            None => seen_bodies.insert(v.to_string()),
        })
        .filter_map(|v| ledger_row(&v))
        .collect()
}

fn hook_rows(text: &str) -> Vec<Row> {
    json_lines(text)
        .filter_map(|v| {
            let ts = text_field(&v, "ts")?;
            let hook = text_field(&v, "hook");
            let event = if v.get("event").and_then(Value::as_str) == Some("deny") {
                let surface = hook.as_deref().unwrap_or(MODEL_GUARD);
                ErrorEvent::new(&ts, Source::GuardDeny, MODEL_GUARD_DENY_CODE, surface)
            } else if text_field(&v, "error").is_some() {
                let surface = hook.as_deref().unwrap_or(crate::errors::UNCLASSIFIED);
                ErrorEvent::new(&ts, Source::HookCrash, HOOK_CRASH_CODE, surface)
            } else {
                return None;
            };
            from_event(event)
        })
        .collect()
}

fn detector_rows(text: &str) -> Vec<Row> {
    json_lines(text)
        .filter_map(|v| {
            let ts = text_field(&v, "ts")?;
            let code = text_field(&v, "signal")?.replace('-', "_");
            let mut event = ErrorEvent::new(&ts, Source::Detector, &code, SUPERVISOR_SURFACE);
            event.session = text_field(&v, "target_session");
            event.cell = text_field(&v, "cell_id");
            event.job = text_field(&v, "job_id");
            let mut row = from_event(event)?;
            row.id = text_field(&v, "id");
            Some(row)
        })
        .collect()
}

fn stall_row(job: &Value) -> Option<Row> {
    if job.get("last_status").and_then(Value::as_str) != Some("stalled") {
        return None;
    }
    let ts = text_field(job, "created_at")?;
    let mut event = ErrorEvent::new(&ts, Source::JobStall, STALL_CODE, STALL_SURFACE);
    event.feature = text_field(job, "feature");
    event.job = text_field(job, "job_id");
    event.cell = text_field(job, "cell_id");
    from_event(event)
}

fn recovery_index(timings: &str) -> RecoveryIndex {
    let mut index = RecoveryIndex::new();
    for v in json_lines(timings) {
        if v.get("ok").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let (Some(cmd), Some(session), Some(at)) =
            (text_field(&v, "cmd"), text_field(&v, "session"), text_field(&v, "ts").and_then(|t| parse_stamp(&t)))
        else {
            continue;
        };
        index.entry((cmd, session)).or_default().push(at);
    }
    for stamps in index.values_mut() {
        stamps.sort();
    }
    index
}

fn is_recovered(row: &Row, index: &RecoveryIndex) -> bool {
    if row.source != Source::CliRefusal.as_str() {
        return false;
    }
    let Some(session) = &row.session else { return false };
    let Some(stamps) = index.get(&(row.surface.clone(), session.clone())) else { return false };
    let from = stamps.partition_point(|t| *t <= row.at);
    stamps.get(from).is_some_and(|t| *t - row.at <= Duration::minutes(RECOVERY_WINDOW_MINUTES))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Origin {
    Agent,
    Framework,
    Environment,
    Requirement,
    GuardDenied,
}

impl Origin {
    fn word(self) -> &'static str {
        match self {
            Origin::Agent => "agent",
            Origin::Framework => "framework",
            Origin::Environment => "environment",
            Origin::Requirement => "requirement",
            Origin::GuardDenied => "guard_denied",
        }
    }
}

const REQUIREMENT_MARKERS: [&str; 4] = ["missing", "required", "no_spec", "unspecified"];

fn origin_of(row: &Row) -> Origin {
    let bee_raised = row.surface == "bee" || row.surface.starts_with("bee ");
    match row.source.as_str() {
        "guard-deny" => Origin::GuardDenied,
        "hook-crash" | "detector" => Origin::Framework,
        _ if REQUIREMENT_MARKERS.iter().any(|m| row.code.contains(m)) => Origin::Requirement,
        "tool-failure" if bee_raised => Origin::Framework,
        "tool-failure" | "job-stall" => Origin::Environment,
        _ => Origin::Agent,
    }
}

fn group_key(row: &Row, by: GroupBy) -> String {
    match by {
        GroupBy::Fingerprint => row.fingerprint.clone(),
        GroupBy::Source => row.source.clone(),
        GroupBy::Feature => row.feature.clone().unwrap_or_else(|| NONE_KEY.to_string()),
        GroupBy::Role => row.role.clone().unwrap_or_else(|| NONE_KEY.to_string()),
        GroupBy::Pattern => row.pattern.clone().unwrap_or_else(|| NONE_KEY.to_string()),
        GroupBy::Origin => origin_of(row).word().to_string(),
    }
}

struct Acc {
    group: Group,
    by_fingerprint: BTreeMap<String, (usize, String, String, String)>,
}

fn finish(acc: Acc, by: GroupBy) -> Group {
    let mut group = acc.group;
    let dominant = acc
        .by_fingerprint
        .iter()
        .max_by(|a, b| a.1 .0.cmp(&b.1 .0).then_with(|| b.0.cmp(a.0)))
        .map(|(fp, (_, source, code, surface))| (fp.clone(), source.clone(), code.clone(), surface.clone()));
    if let Some((fp, source, code, surface)) = dominant {
        group.source = source;
        group.code = code;
        group.surface = surface;
        group.fingerprint = (by == GroupBy::Fingerprint).then_some(fp);
    }
    group
}

fn build(rows: &[Row], index: &RecoveryIndex, opts: &Opts) -> Report {
    let mut report = Report { by: Some(opts.by), ..Report::default() };
    let mut accs: BTreeMap<String, Acc> = BTreeMap::new();
    for row in rows.iter().filter(|r| opts.since.is_none_or(|since| r.at >= since)) {
        report.total += 1;
        if row.code == crate::errors::UNCLASSIFIED {
            report.unclassified += 1;
        }
        if row.source == Source::CliRefusal.as_str() {
            report.refusals += 1;
            if row.feature.is_some() {
                report.refusals_with_feature += 1;
            }
        }
        let key = group_key(row, opts.by);
        let acc = accs.entry(key.clone()).or_insert_with(|| Acc {
            group: Group { key, ..Group::default() },
            by_fingerprint: BTreeMap::new(),
        });
        let group = &mut acc.group;
        group.count += 1;
        if group.first.as_ref().is_none_or(|(at, _)| row.at < *at) {
            group.first = Some((row.at, row.ts.clone()));
        }
        if group.last.as_ref().is_none_or(|(at, _)| row.at > *at) {
            group.last = Some((row.at, row.ts.clone()));
        }
        if let Some(feature) = &row.feature {
            group.features.insert(feature.clone());
        }
        if let Some(pattern) = &row.pattern {
            group.patterns.insert(pattern.clone());
        }
        if is_recovered(row, index) {
            group.recovered += 1;
        }
        let seen = acc
            .by_fingerprint
            .entry(row.fingerprint.clone())
            .or_insert_with(|| (0, row.source.clone(), row.code.clone(), row.surface.clone()));
        seen.0 += 1;
    }
    let mut groups: Vec<Group> = accs.into_values().map(|acc| finish(acc, opts.by)).collect();
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
    report.group_count = groups.len();
    groups.truncate(opts.limit);
    report.groups = groups;
    report
}

fn share(count: usize, total: usize) -> Option<f64> {
    (total > 0).then(|| (count as f64 / total as f64 * 1000.0).round() / 1000.0)
}

fn percent_line(label: &str, count: usize, total: usize) -> String {
    match share(count, total) {
        Some(s) => format!("{label}: {count} of {total} ({:.1}%)", s * 100.0),
        None => format!("{label}: none recorded"),
    }
}

fn render_text(report: &Report) -> String {
    if report.total == 0 {
        return "no error events recorded".to_string();
    }
    let by = report.by.map_or("fingerprint", GroupBy::word);
    let mut lines = vec![format!(
        "Error ledger — {} events in {} groups, top {} by {by}",
        report.total,
        report.group_count,
        report.groups.len()
    )];
    for (i, g) in report.groups.iter().enumerate() {
        let features = if g.features.is_empty() {
            "none".to_string()
        } else {
            g.features.iter().cloned().collect::<Vec<_>>().join(", ")
        };
        let stamp = |s: &Option<(Stamp, String)>| s.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        lines.push(format!("{}. {}  count {}  recovered {}", i + 1, g.key, g.count, g.recovered));
        lines.push(format!("   source {}  code {}  surface {}", g.source, g.code, g.surface));
        lines.push(format!("   first {}  last {}  features {features}", stamp(&g.first), stamp(&g.last)));
        if !g.patterns.is_empty() {
            lines.push(format!("   patterns {}", g.patterns.iter().cloned().collect::<Vec<_>>().join(", ")));
        }
    }
    lines.push(percent_line("unclassified", report.unclassified, report.total));
    lines.push(percent_line("cli-refusal rows with a feature", report.refusals_with_feature, report.refusals));
    lines.join("\n")
}

fn share_value(count: usize, total: usize) -> Value {
    json!({"count": count, "total": total, "share": share(count, total)})
}

fn render_json(report: &Report) -> Value {
    let groups: Vec<Value> = report
        .groups
        .iter()
        .map(|g| {
            json!({
                "key": g.key,
                "fingerprint": g.fingerprint,
                "count": g.count,
                "first_seen": g.first.as_ref().map(|(_, t)| t),
                "last_seen": g.last.as_ref().map(|(_, t)| t),
                "features": g.features,
                "patterns": g.patterns,
                "source": g.source,
                "code": g.code,
                "surface": g.surface,
                "recovered": g.recovered,
            })
        })
        .collect();
    json!({
        "by": report.by.map_or("fingerprint", GroupBy::word),
        "total": report.total,
        "group_count": report.group_count,
        "groups": groups,
        "unclassified": share_value(report.unclassified, report.total),
        "cli_refusal_with_feature": share_value(report.refusals_with_feature, report.refusals),
    })
}

fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

fn job_records(mailbox: &Path) -> Vec<Value> {
    std::fs::read_dir(mailbox)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| serde_json::from_str::<Value>(&read_text(&entry.path().join("job.json"))).ok())
        .collect()
}

fn stalled_job_rows(jobs: &[Value]) -> Vec<Row> {
    jobs.iter().filter_map(stall_row).collect()
}

fn fill_from_jobs(rows: &mut [Row], jobs: &[Value]) {
    let by_id: HashMap<String, &Value> =
        jobs.iter().filter_map(|job| Some((text_field(job, "job_id")?, job))).collect();
    for row in rows.iter_mut() {
        let Some(job) = row.job.as_deref().and_then(|id| by_id.get(id)) else { continue };
        if row.cell.is_none() {
            row.cell = text_field(job, "cell_id");
        }
        if row.role.is_none() {
            row.role = text_field(job, "role");
        }
        if row.feature.is_none() {
            row.feature = text_field(job, "feature");
        }
    }
}

fn tag_critical_patterns(rows: Vec<Row>, signatures: &[CriticalSignature]) -> Vec<Row> {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut tagged = Vec::new();
    for mut row in rows {
        if let Some(id) = &row.id
            && !seen.insert((row.source.clone(), id.clone()))
        {
            continue;
        }
        row.pattern = row.detail.as_deref().and_then(|text| matching_pattern(signatures, text)).map(str::to_string);
        tagged.push(row);
    }
    tagged
}

fn critical_signatures(root: &Path) -> Vec<CriticalSignature> {
    crate::verbs::knowledge::report::critical_signatures(root)
        .iter()
        .filter_map(|(id, pattern)| CriticalSignature::compile(id, pattern))
        .collect()
}

fn read_rows(root: &Path) -> (Vec<Row>, RecoveryIndex) {
    collect_rows(root, ledger_rows)
}

fn read_report_rows(root: &Path) -> (Vec<Row>, RecoveryIndex) {
    collect_rows(root, deduped_ledger_rows)
}

fn collect_rows(root: &Path, ledger: fn(&str) -> Vec<Row>) -> (Vec<Row>, RecoveryIndex) {
    let bee = root.join(".bee");
    let logs = bee.join("logs");
    let mut rows = ledger(&crate::fsutil::read_log_text(&logs.join("errors.jsonl")).unwrap_or_default());
    rows.extend(hook_rows(&crate::fsutil::read_log_text(&logs.join("hooks.jsonl")).unwrap_or_default()));
    rows.extend(detector_rows(&read_text(&bee.join("supervisor").join("events.jsonl"))));
    let jobs = job_records(&bee.join("mailbox"));
    rows.extend(stalled_job_rows(&jobs));
    fill_from_jobs(&mut rows, &jobs);
    (rows, recovery_index(&crate::fsutil::read_log_text(&logs.join("timings.jsonl")).unwrap_or_default()))
}

pub(crate) fn error_rows(root: &Path) -> Vec<Row> {
    read_rows(root).0
}

pub(crate) fn error_event_times(root: &Path) -> Vec<Stamp> {
    error_rows(root).into_iter().map(|row| row.at).collect()
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "errors" {
        return None;
    }
    let opts = parse(&args[2..])?;
    Some(run(&opts, t0))
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee {CMD}: no current directory");
        return ExitCode::FAILURE;
    };
    let roots = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r,
        RootsWt::Unsupported(why) => return emit_unsupported_root(&cwd, CMD, opts.json, t0, &why),
        RootsWt::None => return emit_no_root_error(&cwd, CMD, opts.json, t0),
    };
    let root = roots.main_root();
    let (mut rows, index) = read_report_rows(&root);
    if matches!(opts.by, GroupBy::Pattern | GroupBy::Origin) {
        rows = tag_critical_patterns(rows, &critical_signatures(&root));
    }
    let report = build(&rows, &index, opts);
    if opts.json {
        println!("{}", jsjson::stringify_pretty(&render_json(&report)));
    } else {
        println!("{}", render_text(&report));
    }
    record_timing(&roots.root, CMD, t0, true);
    ExitCode::SUCCESS
}
