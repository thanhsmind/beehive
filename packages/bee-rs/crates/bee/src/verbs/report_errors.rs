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
    let mut rows = ledger(&read_text(&logs.join("errors.jsonl")));
    rows.extend(hook_rows(&read_text(&logs.join("hooks.jsonl"))));
    rows.extend(detector_rows(&read_text(&bee.join("supervisor").join("events.jsonl"))));
    let jobs = job_records(&bee.join("mailbox"));
    rows.extend(stalled_job_rows(&jobs));
    fill_from_jobs(&mut rows, &jobs);
    (rows, recovery_index(&read_text(&logs.join("timings.jsonl"))))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ts: &str) -> Stamp {
        DateTime::parse_from_rfc3339(ts).unwrap().with_timezone(&Utc)
    }

    fn row(ts: &str, source: &str, code: &str, surface: &str, feature: Option<&str>) -> Row {
        let source_enum = match source {
            "cli-refusal" => Source::CliRefusal,
            "guard-deny" => Source::GuardDeny,
            _ => Source::ToolFailure,
        };
        Row {
            at: at(ts),
            ts: ts.to_string(),
            source: source.to_string(),
            code: code.to_string(),
            surface: surface.to_string(),
            fingerprint: crate::errors::fingerprint(source_enum, code, surface),
            feature: feature.map(str::to_string),
            role: None,
            session: None,
            cell: None,
            job: None,
            detail: None,
            pattern: None,
            id: None,
        }
    }

    fn opts(by: GroupBy, limit: usize) -> Opts {
        Opts { json: false, since: None, by, limit }
    }

    fn args(tokens: &[&str]) -> Vec<OsString> {
        tokens.iter().map(OsString::from).collect()
    }

    fn many(code: &str, surface: &str, n: usize, feature: Option<&str>) -> Vec<Row> {
        (0..n)
            .map(|i| row(&format!("2026-12-10T10:{i:02}:00Z"), "cli-refusal", code, surface, feature))
            .collect()
    }

    #[test]
    fn report_errors_lists_the_top_ten_fingerprints_by_count_with_the_group_facts() {
        let mut rows = Vec::new();
        for n in 1..=12usize {
            rows.extend(many(&format!("code_{n:02}"), "cells finish", n, Some("alpha")));
        }
        rows.push(row("2026-12-11T09:00:00Z", "cli-refusal", "code_12", "cells finish", Some("beta")));
        let index = RecoveryIndex::new();
        let report = build(&rows, &index, &opts(GroupBy::Fingerprint, DEFAULT_LIMIT));
        assert_eq!(report.group_count, 12);
        assert_eq!(report.groups.len(), 10);
        let top = &report.groups[0];
        assert_eq!(top.count, 13);
        assert_eq!(top.code, "code_12");
        assert_eq!(top.surface, "cells finish");
        assert_eq!(top.source, "cli-refusal");
        assert_eq!(top.first.as_ref().unwrap().1, "2026-12-10T10:00:00Z");
        assert_eq!(top.last.as_ref().unwrap().1, "2026-12-11T09:00:00Z");
        assert_eq!(top.features.iter().cloned().collect::<Vec<_>>(), vec!["alpha", "beta"]);
        assert_eq!(report.groups[1].count, 11);
        assert_eq!(report.groups[9].count, 3);

        let text = render_text(&report);
        assert!(text.contains("code_12"), "{text}");
        assert!(text.contains("2026-12-10T10:00:00Z"), "{text}");
        assert!(text.contains("2026-12-11T09:00:00Z"), "{text}");
        assert!(text.contains("alpha, beta"), "{text}");
        assert!(text.contains("recovered 0"), "{text}");

        let doc = render_json(&report);
        assert_eq!(doc["groups"].as_array().unwrap().len(), 10);
        assert_eq!(doc["groups"][0]["count"], 13);
        assert_eq!(doc["groups"][0]["first_seen"], "2026-12-10T10:00:00Z");
        assert_eq!(doc["groups"][0]["last_seen"], "2026-12-11T09:00:00Z");
        assert_eq!(doc["groups"][0]["features"], json!(["alpha", "beta"]));
        assert_eq!(doc["groups"][0]["code"], "code_12");
        assert_eq!(doc["groups"][0]["surface"], "cells finish");
        assert_eq!(doc["groups"][0]["recovered"], 0);
        assert_eq!(doc["total"], 78 + 1);
        assert_eq!(doc["group_count"], 12);
    }

    #[test]
    fn report_errors_reads_hook_crash_and_model_guard_deny_rows_from_the_hook_log() {
        let text = concat!(
            "{\"ts\":\"2026-12-01T00:00:00.000Z\",\"hook\":\"write-guard\",\"source\":\"claude\",\"error\":\"boom\"}\n",
            "{\"ts\":\"2026-12-01T00:00:01.000Z\",\"hook\":\"model-guard\",\"event\":\"deny\",\"tool_name\":\"Agent\"}\n",
            "{\"ts\":\"2026-12-01T00:00:02.000Z\",\"hook\":\"model-guard\",\"event\":\"allow\"}\n",
            "not json\n",
        );
        let rows = hook_rows(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].source, "hook-crash");
        assert_eq!(rows[0].surface, "write-guard");
        assert_eq!(rows[1].source, "guard-deny");
        assert_eq!(rows[1].surface, "model-guard");
        assert_eq!(rows[0].fingerprint.len(), 12);
        assert_eq!(rows[0].ts, "2026-12-01T00:00:00.000Z");
    }

    #[test]
    fn report_errors_reads_detector_events_and_stalled_jobs() {
        let events = "{\"id\":\"a\",\"ts\":\"2026-12-02T00:00:00.000Z\",\"signal\":\"boundary-approach\",\"target_session\":\"s-1\"}\n{\"ts\":\"2026-12-02T00:00:01Z\"}\n";
        let rows = detector_rows(events);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].source, "detector");
        assert_eq!(rows[0].code, "boundary_approach");
        assert_eq!(rows[0].session.as_deref(), Some("s-1"));

        let stalled = json!({"job_id": "j1", "last_status": "stalled", "created_at": "2026-12-03T00:00:00+00:00", "feature": "f1"});
        let stall = stall_row(&stalled).unwrap();
        assert_eq!(stall.source, "job-stall");
        assert_eq!(stall.feature.as_deref(), Some("f1"));
        assert!(stall_row(&json!({"last_status": "recovered", "created_at": "2026-12-03T00:00:00Z"})).is_none());
        assert!(stall_row(&json!({"created_at": "2026-12-03T00:00:00Z"})).is_none());
    }

    #[test]
    fn report_errors_reads_the_ledger_rows_and_skips_rows_it_cannot_place() {
        let text = concat!(
            "{\"schema\":\"bee-error/1\",\"ts\":\"2026-12-05T00:00:00.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"cells add\",\"fingerprint\":\"abcdef012345\",\"feature\":\"f\",\"session\":\"s\",\"role\":null}\n",
            "{\"schema\":\"bee-error/1\",\"ts\":\"yesterday\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"cells add\",\"fingerprint\":\"abcdef012345\"}\n",
            "garbage\n",
        );
        let rows = ledger_rows(text);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].fingerprint, "abcdef012345");
        assert_eq!(rows[0].feature.as_deref(), Some("f"));
        assert_eq!(rows[0].role, None);
        assert_eq!(rows[0].session.as_deref(), Some("s"));
    }

    #[test]
    fn report_errors_fills_cell_role_and_feature_from_the_job_record_when_a_row_lacks_them() {
        let text = concat!(
            "{\"ts\":\"2026-12-05T00:00:00.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"s\",\"fingerprint\":\"abcdef012345\",\"job\":\"job-1\"}\n",
            "{\"ts\":\"2026-12-05T00:00:01.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"s\",\"fingerprint\":\"abcdef012345\",\"job\":\"job-1\",\"feature\":\"own\",\"role\":\"docs\",\"cell\":\"c-own\"}\n",
            "{\"ts\":\"2026-12-05T00:00:02.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"s\",\"fingerprint\":\"abcdef012345\"}\n",
            "{\"ts\":\"2026-12-05T00:00:03.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"s\",\"fingerprint\":\"abcdef012345\",\"job\":\"job-gone\"}\n",
        );
        let jobs = vec![json!({"job_id": "job-1", "cell_id": "c-1", "role": "code", "feature": "feat"})];
        let mut rows = ledger_rows(text);
        fill_from_jobs(&mut rows, &jobs);
        assert_eq!(rows[0].cell.as_deref(), Some("c-1"));
        assert_eq!(rows[0].role.as_deref(), Some("code"));
        assert_eq!(rows[0].feature.as_deref(), Some("feat"));
        assert_eq!(rows[0].job.as_deref(), Some("job-1"));
        assert_eq!(rows[1].cell.as_deref(), Some("c-own"));
        assert_eq!(rows[1].role.as_deref(), Some("docs"));
        assert_eq!(rows[1].feature.as_deref(), Some("own"));
        assert_eq!(rows[2].cell, None);
        assert_eq!(rows[3].cell, None);
    }

    #[test]
    fn report_errors_read_rows_maps_a_ledger_job_through_the_mailbox_job_record() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee/logs")).unwrap();
        std::fs::create_dir_all(root.join(".bee/mailbox/job-7")).unwrap();
        std::fs::write(
            root.join(".bee/mailbox/job-7/job.json"),
            r#"{"job_id":"job-7","cell_id":"c-7","role":"test","feature":"f7"}"#,
        )
        .unwrap();
        std::fs::write(
            root.join(".bee/logs/errors.jsonl"),
            "{\"ts\":\"2026-12-05T00:00:00.000Z\",\"source\":\"guard-deny\",\"code\":\"x_y\",\"surface\":\"s\",\"fingerprint\":\"abcdef012345\",\"job\":\"job-7\"}\n",
        )
        .unwrap();
        let rows = error_rows(root);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cell.as_deref(), Some("c-7"));
        assert_eq!(rows[0].role.as_deref(), Some("test"));
        assert_eq!(rows[0].feature.as_deref(), Some("f7"));
    }

    fn refusal_in_session(ts: &str) -> Row {
        let mut r = row(ts, "cli-refusal", "needs_report", "cells finish", None);
        r.session = Some("s-1".to_string());
        r
    }

    fn ok_timing(ts: &str, cmd: &str, session: &str) -> String {
        format!("{{\"ts\":\"{ts}\",\"cmd\":\"{cmd}\",\"ms\":5,\"ok\":true,\"feature\":null,\"session\":\"{session}\"}}\n")
    }

    #[test]
    fn report_errors_counts_a_refusal_followed_by_an_ok_row_inside_ten_minutes_as_recovered() {
        let refusal = refusal_in_session("2026-12-10T10:00:00Z");
        let inside = recovery_index(&ok_timing("2026-12-10T10:09:30Z", "cells finish", "s-1"));
        assert!(is_recovered(&refusal, &inside));
        let report = build(&[refusal.clone()], &inside, &opts(GroupBy::Fingerprint, 10));
        assert_eq!(report.groups[0].recovered, 1);

        let outside = recovery_index(&ok_timing("2026-12-10T10:11:00Z", "cells finish", "s-1"));
        assert!(!is_recovered(&refusal, &outside));
        let report = build(&[refusal.clone()], &outside, &opts(GroupBy::Fingerprint, 10));
        assert_eq!(report.groups[0].recovered, 0);
    }

    #[test]
    fn report_errors_does_not_count_another_verb_another_session_or_an_earlier_row_as_recovery() {
        let refusal = refusal_in_session("2026-12-10T10:00:00Z");
        for line in [
            ok_timing("2026-12-10T10:02:00Z", "cells add", "s-1"),
            ok_timing("2026-12-10T10:02:00Z", "cells finish", "s-2"),
            ok_timing("2026-12-10T09:58:00Z", "cells finish", "s-1"),
            "{\"ts\":\"2026-12-10T10:02:00Z\",\"cmd\":\"cells finish\",\"ok\":false,\"session\":\"s-1\"}\n".to_string(),
        ] {
            assert!(!is_recovered(&refusal, &recovery_index(&line)), "{line}");
        }
        let mut sessionless = refusal.clone();
        sessionless.session = None;
        let index = recovery_index("{\"ts\":\"2026-12-10T10:02:00Z\",\"cmd\":\"cells finish\",\"ok\":true,\"session\":null}\n");
        assert!(!is_recovered(&sessionless, &index));
    }

    #[test]
    fn report_errors_since_by_and_limit_shape_the_groups() {
        let mut rows = many("code_a", "cells add", 3, Some("alpha"));
        rows.extend(many("code_b", "cells finish", 2, Some("beta")));
        let mut tool = row("2026-12-11T10:00:00Z", "tool-failure", "tool_error", "Bash", None);
        tool.role = Some("code".to_string());
        rows.push(tool);
        let index = RecoveryIndex::new();

        let by_feature = build(&rows, &index, &opts(GroupBy::Feature, 10));
        let keys: Vec<(&str, usize)> = by_feature.groups.iter().map(|g| (g.key.as_str(), g.count)).collect();
        assert_eq!(keys, vec![("alpha", 3), ("beta", 2), ("(none)", 1)]);

        let by_source = build(&rows, &index, &opts(GroupBy::Source, 10));
        let keys: Vec<(&str, usize)> = by_source.groups.iter().map(|g| (g.key.as_str(), g.count)).collect();
        assert_eq!(keys, vec![("cli-refusal", 5), ("tool-failure", 1)]);

        let by_role = build(&rows, &index, &opts(GroupBy::Role, 10));
        let keys: Vec<(&str, usize)> = by_role.groups.iter().map(|g| (g.key.as_str(), g.count)).collect();
        assert_eq!(keys, vec![("(none)", 5), ("code", 1)]);

        let limited = build(&rows, &index, &opts(GroupBy::Fingerprint, 1));
        assert_eq!(limited.groups.len(), 1);
        assert_eq!(limited.group_count, 3);

        let since = Opts { json: false, since: Some(at("2026-12-10T10:02:00Z")), by: GroupBy::Fingerprint, limit: 10 };
        let recent = build(&rows, &index, &since);
        assert_eq!(recent.total, 2);
        assert_eq!(recent.groups.iter().map(|g| g.count).sum::<usize>(), 2);
    }

    #[test]
    fn report_errors_parses_its_flags_and_refuses_unknown_values() {
        let o = parse(&args(&["--by", "role", "--limit=3", "--since", "48h", "--json"])).unwrap();
        assert_eq!(o.by, GroupBy::Role);
        assert_eq!(o.limit, 3);
        assert!(o.json);
        assert!(o.since.is_some());
        let d = parse(&args(&[])).unwrap();
        assert_eq!((d.by, d.limit, d.json, d.since.is_none()), (GroupBy::Fingerprint, 10, false, true));
        assert!(parse(&args(&["--by", "color"])).is_none());
        assert!(parse(&args(&["--limit", "0"])).is_none());
        assert!(parse(&args(&["--limit", "x"])).is_none());
        assert!(parse(&args(&["--since", "soon"])).is_none());
        assert!(parse(&args(&["--nope"])).is_none());
        assert!(parse(&args(&["--by"])).is_none());
    }

    #[test]
    fn report_errors_prints_the_unclassified_share_and_the_cli_refusal_feature_share() {
        let mut rows = many("unclassified", "cells add", 1, None);
        rows.extend(many("code_a", "cells add", 3, Some("alpha")));
        rows.push(row("2026-12-11T10:00:00Z", "tool-failure", "tool_error", "Bash", None));
        let report = build(&rows, &RecoveryIndex::new(), &opts(GroupBy::Fingerprint, 10));
        assert_eq!((report.unclassified, report.total), (1, 5));
        assert_eq!((report.refusals_with_feature, report.refusals), (3, 4));
        let text = render_text(&report);
        assert!(text.contains("unclassified: 1 of 5 (20.0%)"), "{text}");
        assert!(text.contains("cli-refusal rows with a feature: 3 of 4 (75.0%)"), "{text}");
        let doc = render_json(&report);
        assert_eq!(doc["unclassified"], json!({"count": 1, "total": 5, "share": 0.2}));
        assert_eq!(doc["cli_refusal_with_feature"], json!({"count": 3, "total": 4, "share": 0.75}));

        let none = build(&[], &RecoveryIndex::new(), &opts(GroupBy::Fingerprint, 10));
        assert_eq!(render_json(&none)["unclassified"]["share"], Value::Null);
    }

    #[test]
    fn report_errors_says_no_error_events_recorded_when_there_is_nothing() {
        let report = build(&[], &RecoveryIndex::new(), &opts(GroupBy::Fingerprint, 10));
        assert!(render_text(&report).contains("no error events recorded"));
        assert_eq!(render_json(&report)["total"], 0);
        assert_eq!(render_json(&report)["groups"], json!([]));
    }

    struct Cwd {
        _lock: std::sync::MutexGuard<'static, ()>,
        orig: std::path::PathBuf,
    }

    impl Cwd {
        fn enter(target: &Path) -> Self {
            let lock = crate::verbs::drivers::TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let orig = std::env::current_dir().unwrap();
            std::env::set_current_dir(target).unwrap();
            Cwd { _lock: lock, orig }
        }
    }

    impl Drop for Cwd {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.orig);
        }
    }

    fn onboarded_repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        tmp
    }

    #[test]
    fn report_errors_exits_zero_on_a_store_with_no_error_source_and_writes_only_timings() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let _cwd = Cwd::enter(&root);
        let code = try_native(&args(&["report", "errors"]), Instant::now());
        assert_eq!(code, Some(ExitCode::SUCCESS));
        assert!(!root.join(".bee").join("logs").join("errors.jsonl").exists());
        let written: Vec<String> = std::fs::read_dir(root.join(".bee").join("logs"))
            .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        assert!(written.iter().all(|n| n == "timings.jsonl"), "{written:?}");
    }

    #[test]
    fn report_errors_reads_every_source_without_writing_any_store() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let bee = root.join(".bee");
        std::fs::create_dir_all(bee.join("logs")).unwrap();
        std::fs::create_dir_all(bee.join("supervisor")).unwrap();
        std::fs::create_dir_all(bee.join("mailbox").join("job-1")).unwrap();
        std::fs::write(
            bee.join("logs").join("hooks.jsonl"),
            "{\"ts\":\"2026-12-01T00:00:00.000Z\",\"hook\":\"write-guard\",\"error\":\"boom\"}\n{\"ts\":\"2026-12-01T00:00:01.000Z\",\"hook\":\"model-guard\",\"event\":\"deny\"}\n",
        )
        .unwrap();
        std::fs::write(
            bee.join("supervisor").join("events.jsonl"),
            "{\"ts\":\"2026-12-02T00:00:00.000Z\",\"signal\":\"budget-80\"}\n",
        )
        .unwrap();
        std::fs::write(
            bee.join("mailbox").join("job-1").join("job.json"),
            "{\"job_id\":\"job-1\",\"last_status\":\"stalled\",\"created_at\":\"2026-12-03T00:00:00+00:00\"}",
        )
        .unwrap();
        std::fs::write(
            bee.join("logs").join("errors.jsonl"),
            "{\"schema\":\"bee-error/1\",\"ts\":\"2026-12-04T00:00:00.000Z\",\"source\":\"cli-refusal\",\"code\":\"x_y\",\"surface\":\"cells add\",\"fingerprint\":\"abcdef012345\"}\n",
        )
        .unwrap();
        let before: Vec<(String, u64)> = snapshot(&bee);
        let (rows, _) = read_rows(&root);
        let mut sources: Vec<&str> = rows.iter().map(|r| r.source.as_str()).collect();
        sources.sort();
        assert_eq!(sources, vec!["cli-refusal", "detector", "guard-deny", "hook-crash", "job-stall"]);
        assert_eq!(snapshot(&bee), before);
    }

    fn snapshot(dir: &Path) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    let len = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    out.push((p.to_string_lossy().into_owned(), len));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn report_errors_is_in_the_registry_and_its_help_lists_its_flags() {
        let entry = crate::catalog::entries().iter().find(|e| e.name == "report.errors").expect("report.errors entry");
        assert_eq!(entry.invoke, "bee report errors");
        for flag in ["since", "by", "limit", "json"] {
            assert!(entry.properties.contains_key(flag), "{flag}");
        }
        assert!(entry.required.is_empty());
    }

    fn origin_counts(rows: &[Row]) -> Vec<(String, usize)> {
        let report = build(rows, &RecoveryIndex::new(), &opts(GroupBy::Origin, 10));
        report.groups.iter().map(|g| (g.key.clone(), g.count)).collect()
    }

    fn source_row(source: &str, code: &str, surface: &str) -> Row {
        let mut r = row("2026-12-10T10:00:00Z", source, code, surface, None);
        r.fingerprint = format!("{source}/{code}/{surface}");
        r
    }

    #[test]
    fn deduped_ledger_rows_count_a_replayed_id_less_row_once_and_keep_a_distinct_one() {
        let line = |fingerprint: &str, detail: &str| {
            format!(
                r#"{{"schema":"bee-error/1","ts":"2026-12-10T10:00:00Z","source":"tool-failure","code":"tool_error","surface":"bee ci","fingerprint":"{fingerprint}","detail":"{detail}"}}"#
            )
        };
        let text = [line("release", "release-on-red"), line("release", "release-on-red"), line("other", "another failure")].join("\n");
        let rows = deduped_ledger_rows(&text);
        let report = build(&rows, &RecoveryIndex::new(), &opts(GroupBy::Fingerprint, 10));
        let counts: Vec<(String, usize)> = report.groups.iter().map(|g| (g.key.clone(), g.count)).collect();
        assert_eq!(report.total, 2);
        assert_eq!(counts.iter().find(|(k, _)| k == "release").map(|(_, n)| *n), Some(1));
        assert_eq!(counts.iter().find(|(k, _)| k == "other").map(|(_, n)| *n), Some(1));
        assert_eq!(ledger_rows(&text).len(), 3);
    }

    #[test]
    fn deduped_ledger_rows_dedup_rows_with_an_id_by_id_alone() {
        let line = |id: &str, ts: &str| {
            format!(
                r#"{{"id":"{id}","ts":"{ts}","source":"tool-failure","code":"tool_error","surface":"bee ci","fingerprint":"f1"}}"#
            )
        };
        let text = [line("e1", "2026-12-10T10:00:00Z"), line("e1", "2026-12-10T10:00:05Z"), line("e2", "2026-12-10T10:00:00Z")].join("\n");
        assert_eq!(deduped_ledger_rows(&text).len(), 2);
    }

    #[test]
    fn tagging_keeps_distinct_detector_events_that_share_ts_and_signal() {
        let detector = |id: Option<&str>| {
            let mut r = source_row("detector", "boundary_approach", "supervisor");
            r.id = id.map(str::to_string);
            r
        };
        let rows = vec![detector(Some("evt-1")), detector(Some("evt-2")), detector(None), detector(None), detector(Some("evt-1"))];
        let tagged = tag_critical_patterns(rows, &[]);
        assert_eq!(tagged.len(), 4);
        assert_eq!(origin_counts(&tagged), vec![("framework".to_string(), 4)]);
    }

    #[test]
    fn report_errors_by_origin_maps_each_source_to_its_origin() {
        let cases = [
            ("cli-refusal", "some_refusal", "cells add", "agent"),
            ("worker-status", "blocked", "herding", "agent"),
            ("stop-block", "stop_blocked", "stop", "agent"),
            ("hook-crash", "hook_crash", "pre-tool", "framework"),
            ("detector", "stuck_loop", "supervisor", "framework"),
            ("tool-failure", "tool_error", "bee cells add", "framework"),
            ("tool-failure", "tool_exit_code", "Bash", "environment"),
            ("job-stall", "stalled", "herding job", "environment"),
            ("cli-refusal", "missing_required", "gate approve", "requirement"),
            ("cli-refusal", "no_spec", "cells add", "requirement"),
        ];
        for (source, code, surface, origin) in cases {
            assert_eq!(origin_counts(&[source_row(source, code, surface)]), vec![(origin.to_string(), 1)], "{source} {code}");
        }
    }

    #[test]
    fn report_errors_by_origin_keeps_guard_denials_out_of_the_crash_counts() {
        let rows = vec![
            source_row("guard-deny", "model_guard_deny", "model-guard"),
            source_row("guard-deny", "model_guard_deny", "model-guard"),
            source_row("hook-crash", "hook_crash", "model-guard"),
        ];
        assert_eq!(origin_counts(&rows), vec![("guard_denied".to_string(), 2), ("framework".to_string(), 1)]);
        let denied = rows.iter().filter(|r| origin_of(r) == Origin::GuardDenied).count();
        let crashed = rows.iter().filter(|r| r.code == HOOK_CRASH_CODE && origin_of(r) == Origin::Framework).count();
        assert_eq!((denied, crashed), (2, 1));
    }

    #[test]
    fn report_errors_by_origin_shows_the_matched_pattern_ids() {
        let mut tagged = source_row("tool-failure", "tool_error", "bee ci");
        tagged.pattern = Some("release-on-red".to_string());
        let report = build(&[tagged, source_row("cli-refusal", "x", "y")], &RecoveryIndex::new(), &opts(GroupBy::Origin, 10));
        let framework = report.groups.iter().find(|g| g.key == "framework").unwrap();
        assert_eq!(framework.patterns.iter().cloned().collect::<Vec<_>>(), vec!["release-on-red"]);
        assert!(render_text(&report).contains("patterns release-on-red"));
        assert_eq!(render_json(&report)["groups"][0]["patterns"], json!([]));
        assert!(parse(&args(&["--by", "origin"])).is_some());
    }
}
