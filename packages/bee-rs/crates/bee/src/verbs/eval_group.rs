use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt, StoreRoots};
use crate::scores::{self, ScoreRow};
use crate::verbs::eval_l0::{self, Facts, Window};
use crate::verbs::eval_proposals::{self as proposals, Check, ProposalEvent};
use crate::verbs::report_errors::{error_rows, Row};
use crate::verbs::upkeep_group::{eval_l1, EvalConfig};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "eval run";
const BACKFILL_CMD: &str = "eval backfill";
const BACKFILL_SCHEMA: &str = "bee-eval-backfill/1";
const SCHEMA: &str = "bee-eval-report/1";
pub const SUITE_VERSION: &str = "1";
const AUDIT_KIND: &str = "eval-upkeep";
const AUDIT_FEATURE: &str = "upkeep";
const CLI_REFUSAL: &str = "cli-refusal";
const STAMP_FORMAT: &str = "%Y%m%dT%H%M%SZ";

type Stamp = DateTime<Utc>;

#[derive(Debug, PartialEq, Eq)]
struct Opts {
    json: bool,
    dry_run: bool,
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let mut opts = Opts { json: false, dry_run: false };
    for token in tokens {
        match token.to_str()? {
            "--json" => opts.json = true,
            "--dry-run" => opts.dry_run = true,
            _ => return None,
        }
    }
    Some(opts)
}

struct Inputs {
    rows: Vec<Row>,
    since: Option<Stamp>,
    until: Stamp,
    earlier: BTreeSet<String>,
    backlog: Vec<String>,
    closed: Vec<(Stamp, String)>,
    min_count: usize,
    l1: Value,
    l0: Vec<ScoreRow>,
    run: String,
    scores: Vec<ScoreRow>,
    proposals: Vec<ProposalEvent>,
    checks: Vec<Check>,
}

fn share(count: usize, total: usize) -> Value {
    if total == 0 {
        return Value::Null;
    }
    json!((count as f64 / total as f64 * 1000.0).round() / 1000.0)
}

fn stamp_text(at: Stamp) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn build(inputs: &Inputs) -> Value {
    let rows: Vec<&Row> = inputs.rows.iter().filter(|r| inputs.since.is_none_or(|s| r.at > s)).collect();
    let mut groups: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in &rows {
        groups.entry(row.fingerprint.as_str()).or_default().push(row);
    }
    let mut fingerprints: Vec<(usize, Value, bool)> = groups
        .into_iter()
        .map(|(fp, members)| {
            let first = members.iter().min_by_key(|r| r.at).expect("group has a row");
            let last = members.iter().max_by_key(|r| r.at).expect("group has a row");
            let features: BTreeSet<&str> = members.iter().filter_map(|r| r.feature.as_deref()).collect();
            let filed = inputs.backlog.iter().any(|text| text.contains(fp));
            let entry = json!({
                "fingerprint": fp,
                "count": members.len(),
                "code": members[0].code,
                "surface": members[0].surface,
                "source": members[0].source,
                "first": first.ts,
                "last": last.ts,
                "features": features,
                "new": !inputs.earlier.contains(fp),
                "filed": filed,
            });
            (members.len(), entry, filed)
        })
        .collect();
    fingerprints.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1["fingerprint"].as_str().cmp(&b.1["fingerprint"].as_str())));
    let states = proposals::fold(&inputs.proposals);
    let windowed = proposals::window_events(&inputs.rows, &inputs.scores, inputs.since);
    let quiet = |key: &str| windowed.get(key).is_some_and(|times| proposals::is_quiet_retired(states.get(key), times, inputs.min_count));
    let mut candidates: Vec<Value> = fingerprints
        .iter()
        .filter(|(count, entry, filed)| *count >= inputs.min_count && !filed && !quiet(entry["fingerprint"].as_str().unwrap_or_default()))
        .map(|(_, entry, _)| entry["fingerprint"].clone())
        .collect();
    candidates.extend(
        windowed
            .iter()
            .filter(|(key, times)| key.starts_with("check:") && times.len() >= inputs.min_count && !quiet(key))
            .map(|(key, _)| json!(key)),
    );
    let proposals_due: Vec<Value> = proposals::due_keys(&inputs.proposals, &windowed, inputs.min_count).iter().map(proposals::Due::json).collect();
    let verdicts: Vec<Value> = inputs
        .checks
        .iter()
        .map(|c| json!({"key": c.key, "verdict": c.word(), "baseline": c.baseline, "after": c.after, "runs": c.runs}))
        .collect();
    let refusals: Vec<&&Row> = rows.iter().filter(|r| r.source == CLI_REFUSAL).collect();
    let classified = refusals.iter().filter(|r| r.code != crate::errors::UNCLASSIFIED).count();
    let featured = refusals.iter().filter(|r| r.feature.is_some()).count();
    let closed = closed_in(&inputs.closed, inputs.since);
    json!({
        "schema": SCHEMA,
        "suite_version": SUITE_VERSION,
        "ts": stamp_text(inputs.until),
        "outcome": if candidates.is_empty() { "clean" } else { "candidates" },
        "window": {"since": inputs.since.map(stamp_text), "until": stamp_text(inputs.until)},
        "events": rows.len(),
        "fingerprints": fingerprints.into_iter().map(|(_, entry, _)| entry).collect::<Vec<_>>(),
        "candidates": candidates,
        "proposals_due": proposals_due,
        "verdicts": verdicts,
        "closed_features": closed,
        "p0b": {
            "cli_refusals": refusals.len(),
            "classified_share": share(classified, refusals.len()),
            "feature_share": share(featured, refusals.len()),
        },
        "l1": inputs.l1,
        "scores": eval_l0::summary(&inputs.l0, &inputs.run),
    })
}

fn closed_in(closed: &[(Stamp, String)], since: Option<Stamp>) -> Vec<String> {
    let mut names: Vec<String> = closed.iter().filter(|(at, _)| since.is_none_or(|s| *at > s)).map(|(_, f)| f.clone()).collect();
    names.sort();
    names
}

fn parse_stamp(text: &str) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(text.trim()).ok().map(|d| d.with_timezone(&Utc))
}

fn eval_dir(root: &Path) -> PathBuf {
    root.join(".bee").join("eval")
}

fn earlier_fingerprints(root: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for entry in std::fs::read_dir(eval_dir(root)).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Ok(report) = serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap_or_default()) else {
            continue;
        };
        for item in report.get("fingerprints").and_then(Value::as_array).into_iter().flatten() {
            out.extend(item.get("fingerprint").and_then(Value::as_str).map(str::to_string));
        }
    }
    out
}

fn backlog_texts(root: &Path) -> Vec<String> {
    crate::verbs::backlog::fold_pbi_records(root)
        .unwrap_or_default()
        .iter()
        .map(|pbi| {
            let field = |key: &str| pbi.get(key).and_then(Value::as_str).unwrap_or_default();
            format!("{} {}", field("title"), field("cos"))
        })
        .collect()
}

fn closed_features(root: &Path) -> Vec<(Stamp, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root.join(".bee").join("usage")).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Ok(record) = serde_json::from_str::<Value>(&std::fs::read_to_string(&path).unwrap_or_default()) else {
            continue;
        };
        let Some(at) = record.get("closed_at").and_then(Value::as_str).and_then(parse_stamp) else { continue };
        let name = record
            .get("feature")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()));
        out.extend(name.map(|n| (at, n)));
    }
    out
}

fn last_run_at(root: &Path) -> Option<Stamp> {
    let row = crate::audit::rows(root, Some(AUDIT_KIND), None).pop()?;
    parse_stamp(row.get("ts")?.as_str()?)
}

fn status_word(calibrated: bool) -> &'static str {
    if calibrated {
        "calibrated"
    } else {
        "uncalibrated"
    }
}

fn l1_scorers(root: &Path, allowed: bool, facts: &Facts, features: &[String]) -> Vec<Value> {
    let mut ids: Vec<String> = std::fs::read_dir(scores::scorers_dir(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".md").map(str::to_string))
        .collect();
    ids.sort();
    let history = scores::read_rows(root);
    ids.iter()
        .map(|id| match scores::Scorer::load(root, id) {
            Err(why) => json!({"id": id, "rubric_sha": null, "status": "invalid", "sample": [], "error": why}),
            Ok(scorer) => {
                let status = scores::calibration_status(&scorer, &scores::read_calibration(root, id), &history);
                let sample = if allowed && status.calibrated { eval_l0::l1_sample(&facts.cells, features, &scorer) } else { Vec::new() };
                json!({"id": id, "rubric_sha": scorer.rubric_sha, "status": status_word(status.calibrated), "sample": sample})
            }
        })
        .collect()
}

fn l1_block(root: &Path, cfg: &EvalConfig, facts: &Facts, features: &[String]) -> Value {
    let mut l1 = eval_l1(root, cfg);
    let allowed = l1["allowed"].as_bool().unwrap_or(false);
    if let Some(map) = l1.as_object_mut() {
        map.insert("scorers".to_string(), json!(l1_scorers(root, allowed, facts, features)));
    }
    l1
}

fn new_l0(root: &Path, facts: &Facts, rows: &[Row], features: &[String], window: &Window, run: &str, now: Stamp) -> Vec<ScoreRow> {
    let all = eval_l0::candidates(facts, rows, features, window, run, &stamp_text(now));
    eval_l0::fresh(&scores::read_rows(root), all)
}

fn gather(root: &Path, now: Stamp) -> Inputs {
    let cfg = EvalConfig::read(root);
    let rows = error_rows(root);
    let since = last_run_at(root);
    let closed = closed_features(root);
    let features = closed_in(&closed, since);
    let facts = eval_l0::read_facts(root);
    let run = now.format(STAMP_FORMAT).to_string();
    let l0 = new_l0(root, &facts, &rows, &features, &Window { since, until: now }, &run, now);
    let events = proposals::read_events(root);
    let checks = proposals::merged_checks(root, &events, cfg.after_merge_min_runs, cfg.min_scored_after_merge, cfg.moved_ratio, now);
    let mut all_events = events;
    all_events.extend(checks.iter().filter_map(|c| c.event(now)));
    let mut all_scores = scores::read_rows(root);
    all_scores.extend(l0.iter().cloned());
    Inputs {
        scores: all_scores,
        proposals: all_events,
        checks,
        l1: l1_block(root, &cfg, &facts, &features),
        rows,
        since,
        until: now,
        earlier: earlier_fingerprints(root),
        backlog: backlog_texts(root),
        closed,
        min_count: cfg.candidate_min_count,
        l0,
        run,
    }
}

fn append_scores(root: &Path, rows: &[ScoreRow]) -> Result<(), String> {
    rows.iter().try_for_each(|row| scores::append(root, row))
}

fn write_report(root: &Path, report: &Value, now: Stamp) -> Result<String, String> {
    let dir = eval_dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let name = format!("{}.json", now.format(STAMP_FORMAT));
    let path = dir.join(&name);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("a report already exists at {}; wait one second and run again", path.display())
        } else {
            format!("cannot write {}: {e}", path.display())
        }
    })?;
    file.write_all(format!("{}\n", jsjson::stringify_pretty(report)).as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(format!(".bee/eval/{name}"))
}

fn audit_note(report: &Value, relative: &str) -> String {
    let count = |key: &str| report[key].as_array().map_or(0, Vec::len);
    format!(
        "{} {} candidate(s), {} fingerprint(s), {} event(s), {} closed feature(s), report {relative}",
        report["outcome"].as_str().unwrap_or("clean"),
        count("candidates"),
        count("fingerprints"),
        report["events"],
        count("closed_features"),
    )
}

fn execute(root: &Path, opts: &Opts, now: Stamp) -> Result<(Value, Option<String>), String> {
    let inputs = gather(root, now);
    let report = build(&inputs);
    if opts.dry_run {
        return Ok((report, None));
    }
    let relative = write_report(root, &report, now)?;
    append_scores(root, &inputs.l0).map_err(|e| format!("report written to {relative} but the score rows failed: {e}"))?;
    inputs
        .checks
        .iter()
        .filter_map(|c| c.event(now))
        .try_for_each(|e| proposals::append(root, &e))
        .map_err(|e| format!("report written to {relative} but the verdict events failed: {e}"))?;
    crate::audit::append(root, AUDIT_KIND, AUDIT_FEATURE, None, &audit_note(&report, &relative), "bee eval run", None)
        .map_err(|e| format!("report written to {relative} but the audit row failed: {e}"))?;
    Ok((report, Some(relative)))
}

fn render_text(report: &Value, written: &Option<String>) -> String {
    let count = |key: &str| report[key].as_array().map_or(0, Vec::len);
    let mut lines = vec![format!(
        "eval run: {} — {} event(s), {} fingerprint(s), {} candidate(s), {} closed feature(s)",
        report["outcome"].as_str().unwrap_or("clean"),
        report["events"],
        count("fingerprints"),
        count("candidates"),
        count("closed_features"),
    )];
    for fp in report["candidates"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let item = report["fingerprints"].as_array().and_then(|all| all.iter().find(|e| e["fingerprint"] == fp));
        if let Some(item) = item {
            lines.push(format!(
                "  candidate {fp}  count {}  code {}  surface {}",
                item["count"],
                item["code"].as_str().unwrap_or_default(),
                item["surface"].as_str().unwrap_or_default(),
            ));
        }
    }
    for due in report["proposals_due"].as_array().into_iter().flatten() {
        lines.push(format!("  proposal due {}  {}", due["key"].as_str().unwrap_or_default(), due["reason"].as_str().unwrap_or_default()));
    }
    for check in report["verdicts"].as_array().into_iter().flatten() {
        lines.push(format!("  verdict {}  {}  runs {}", check["key"].as_str().unwrap_or_default(), check["verdict"].as_str().unwrap_or_default(), check["runs"]));
    }
    lines.push(format!("scores: {} new L0 row(s), run {}", report["scores"]["new_rows"], report["scores"]["run"].as_str().unwrap_or_default()));
    lines.push(match written {
        Some(path) => format!("report: {path}"),
        None => "dry run: nothing written".to_string(),
    });
    lines.join("\n")
}

struct BackfillOpts {
    json: bool,
    dry_run: bool,
    since: Option<String>,
}

fn parse_backfill(tokens: &[OsString]) -> Option<BackfillOpts> {
    let mut opts = BackfillOpts { json: false, dry_run: false, since: None };
    let mut iter = tokens.iter();
    while let Some(token) = iter.next() {
        match token.to_str()? {
            "--json" => opts.json = true,
            "--dry-run" => opts.dry_run = true,
            "--since" => opts.since = Some(iter.next()?.to_str()?.to_string()),
            _ => return None,
        }
    }
    Some(opts)
}

fn backfill(root: &Path, since: Option<Stamp>, dry_run: bool, now: Stamp) -> Result<Value, String> {
    let features = closed_in(&closed_features(root), since);
    let rows = error_rows(root);
    let run = format!("backfill-{}", now.format(STAMP_FORMAT));
    let facts = eval_l0::read_facts(root);
    let l0 = new_l0(root, &facts, &rows, &features, &Window { since, until: now }, &run, now);
    if !dry_run {
        append_scores(root, &l0)?;
    }
    Ok(json!({
        "schema": BACKFILL_SCHEMA,
        "ts": stamp_text(now),
        "since": since.map(stamp_text),
        "dry_run": dry_run,
        "features": features,
        "scores": eval_l0::summary(&l0, &run),
    }))
}

fn render_backfill(report: &Value) -> String {
    let features = report["features"].as_array().map_or(0, Vec::len);
    let mut lines = vec![format!(
        "eval backfill: {features} feature(s) closed since {} — {} new L0 row(s), run {}",
        report["since"].as_str().unwrap_or("the start"),
        report["scores"]["new_rows"],
        report["scores"]["run"].as_str().unwrap_or_default(),
    )];
    if report["dry_run"] == true {
        lines.push("dry run: nothing written".to_string());
    }
    lines.join("\n")
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "eval" {
        return None;
    }
    match args.get(1)?.to_str()? {
        "run" => Some(run(&parse(&args[2..])?, t0)),
        "backfill" => Some(run_backfill(&parse_backfill(&args[2..])?, t0)),
        _ => None,
    }
}

fn store(cmd: &str, json: bool, t0: Instant) -> Result<StoreRoots, ExitCode> {
    let Ok(cwd) = std::env::current_dir() else {
        eprintln!("bee {cmd}: no current directory");
        return Err(ExitCode::FAILURE);
    };
    match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => Ok(r),
        RootsWt::Unsupported(why) => Err(emit_unsupported_root(&cwd, cmd, json, t0, &why)),
        RootsWt::None => Err(emit_no_root_error(&cwd, cmd, json, t0)),
    }
}

fn fail(cmd: &str, json: bool, why: &str) -> ExitCode {
    if json {
        let mut doc = Map::new();
        doc.insert("error".into(), json!(why));
        println!("{}", jsjson::stringify_pretty(&Value::Object(doc)));
    } else {
        eprintln!("bee {cmd}: {why}");
    }
    ExitCode::FAILURE
}

fn run(opts: &Opts, t0: Instant) -> ExitCode {
    let roots = match store(CMD, opts.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    match execute(&roots.main_root(), opts, Utc::now()) {
        Ok((report, written)) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&report));
            } else {
                println!("{}", render_text(&report, &written));
            }
            if !opts.dry_run {
                record_timing(&roots.root, CMD, t0, true);
            }
            ExitCode::SUCCESS
        }
        Err(why) => fail(CMD, opts.json, &why),
    }
}

fn run_backfill(opts: &BackfillOpts, t0: Instant) -> ExitCode {
    let since = match opts.since.as_deref() {
        None => None,
        Some(text) => match parse_stamp(text) {
            Some(at) => Some(at),
            None => return fail(BACKFILL_CMD, opts.json, "--since needs an ISO-8601 timestamp, for example 2026-12-01T00:00:00Z"),
        },
    };
    let roots = match store(BACKFILL_CMD, opts.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    match backfill(&roots.main_root(), since, opts.dry_run, Utc::now()) {
        Ok(report) => {
            if opts.json {
                println!("{}", jsjson::stringify_pretty(&report));
            } else {
                println!("{}", render_backfill(&report));
            }
            if !opts.dry_run {
                record_timing(&roots.root, BACKFILL_CMD, t0, true);
            }
            ExitCode::SUCCESS
        }
        Err(why) => fail(BACKFILL_CMD, opts.json, &why),
    }
}
