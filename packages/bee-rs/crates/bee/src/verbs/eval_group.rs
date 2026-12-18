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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::{ErrorEvent, Source};

    fn args(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    fn at(ts: &str) -> Stamp {
        parse_stamp(ts).unwrap()
    }

    fn row(ts: &str, source: Source, code: &str, surface: &str, feature: Option<&str>) -> Row {
        let mut event = ErrorEvent::new(ts, source, code, surface);
        event.feature = feature.map(str::to_string);
        Row {
            at: at(ts),
            ts: ts.to_string(),
            source: event.source.as_str().to_string(),
            code: event.code,
            surface: event.surface,
            fingerprint: event.fingerprint,
            feature: event.feature,
            role: None,
            session: None,
            cell: None,
            job: None,
            detail: None,
            pattern: None,
            id: None,
        }
    }

    fn inputs(rows: Vec<Row>) -> Inputs {
        Inputs {
            rows,
            since: None,
            until: at("2026-12-13T12:00:00Z"),
            earlier: BTreeSet::new(),
            backlog: Vec::new(),
            closed: Vec::new(),
            min_count: 2,
            l1: json!({"min_hours": 24, "last_at": null, "allowed": true, "next_at": null}),
            l0: Vec::new(),
            run: "20261213T120000Z".to_string(),
            scores: Vec::new(),
            proposals: Vec::new(),
            checks: Vec::new(),
        }
    }

    fn repeated(n: usize, code: &str) -> Vec<Row> {
        (0..n).map(|i| row(&format!("2026-12-10T00:00:{i:02}Z"), Source::CliRefusal, code, "cells add", Some("feat-a"))).collect()
    }

    #[test]
    fn eval_run_report_carries_the_schema_window_groups_and_l1() {
        let mut inp = inputs(repeated(3, "bad_flag"));
        inp.rows.push(row("2026-12-11T00:00:00Z", Source::HookCrash, "hook_crash", "write-guard", None));
        let report = build(&inp);
        assert_eq!(report["schema"], "bee-eval-report/1");
        assert_eq!(report["suite_version"], SUITE_VERSION);
        assert_eq!(report["events"], 4);
        assert_eq!(report["window"]["since"], Value::Null);
        assert_eq!(report["window"]["until"], "2026-12-13T12:00:00.000Z");
        assert_eq!(report["l1"]["allowed"], true);
        let first = &report["fingerprints"][0];
        assert_eq!(first["count"], 3);
        assert_eq!(first["code"], "bad_flag");
        assert_eq!(first["surface"], "cells add");
        assert_eq!(first["source"], "cli-refusal");
        assert_eq!(first["first"], "2026-12-10T00:00:00Z");
        assert_eq!(first["last"], "2026-12-10T00:00:02Z");
        assert_eq!(first["features"], json!(["feat-a"]));
        assert_eq!(report["fingerprints"][1]["count"], 1);
    }

    #[test]
    fn eval_run_marks_a_fingerprint_new_unless_an_earlier_report_lists_it() {
        let mut inp = inputs(repeated(1, "bad_flag"));
        inp.rows.push(row("2026-12-11T00:00:00Z", Source::HookCrash, "hook_crash", "write-guard", None));
        let seen = inp.rows[0].fingerprint.clone();
        inp.earlier.insert(seen.clone());
        let report = build(&inp);
        for item in report["fingerprints"].as_array().unwrap() {
            assert_eq!(item["new"], item["fingerprint"] != json!(seen), "{item}");
        }
    }

    #[test]
    fn eval_run_filed_fingerprint_is_never_a_candidate() {
        let mut inp = inputs(repeated(3, "bad_flag"));
        let fp = inp.rows[0].fingerprint.clone();
        let open = build(&inp);
        assert_eq!(open["candidates"], json!([fp]));
        assert_eq!(open["outcome"], "candidates");
        inp.backlog.push(format!("Fix refusal {fp} on cells add"));
        let filed = build(&inp);
        assert_eq!(filed["fingerprints"][0]["filed"], true);
        assert_eq!(filed["candidates"], json!([]));
        assert_eq!(filed["outcome"], "clean");
    }

    #[test]
    fn eval_run_candidate_needs_the_minimum_count_in_the_window() {
        let mut inp = inputs(repeated(2, "bad_flag"));
        inp.min_count = 3;
        assert_eq!(build(&inp)["candidates"], json!([]));
        inp.min_count = 2;
        assert_eq!(build(&inp)["candidates"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn eval_run_window_counts_only_events_and_closed_features_after_the_last_row() {
        let mut inp = inputs(repeated(3, "bad_flag"));
        inp.since = Some(at("2026-12-10T00:00:00Z"));
        inp.closed = vec![(at("2026-12-09T00:00:00Z"), "old".into()), (at("2026-12-11T00:00:00Z"), "fresh".into())];
        let report = build(&inp);
        assert_eq!(report["events"], 2);
        assert_eq!(report["fingerprints"][0]["first"], "2026-12-10T00:00:01Z");
        assert_eq!(report["closed_features"], json!(["fresh"]));
        assert_eq!(report["window"]["since"], "2026-12-10T00:00:00.000Z");
    }

    #[test]
    fn eval_run_prints_the_p0b_shares_over_cli_refusal_rows() {
        let rows = vec![
            row("2026-12-10T00:00:00Z", Source::CliRefusal, "bad_flag", "cells add", Some("f")),
            row("2026-12-10T00:00:01Z", Source::CliRefusal, "unclassified", "cells add", None),
            row("2026-12-10T00:00:02Z", Source::CliRefusal, "bad_flag", "cells add", Some("f")),
            row("2026-12-10T00:00:03Z", Source::CliRefusal, "bad_flag", "cells add", None),
            row("2026-12-10T00:00:04Z", Source::HookCrash, "hook_crash", "write-guard", None),
        ];
        let report = build(&inputs(rows));
        assert_eq!(report["p0b"], json!({"cli_refusals": 4, "classified_share": 0.75, "feature_share": 0.5}));
        assert_eq!(build(&inputs(Vec::new()))["p0b"]["classified_share"], Value::Null);
    }

    fn onboarded_repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        tmp
    }

    fn ledger_line(ts: &str, code: &str) -> String {
        let event = ErrorEvent::new(ts, Source::CliRefusal, code, "cells add");
        format!(
            "{{\"schema\":\"bee-error/1\",\"ts\":\"{ts}\",\"source\":\"cli-refusal\",\"code\":\"{code}\",\"surface\":\"cells add\",\"fingerprint\":\"{}\"}}\n",
            event.fingerprint
        )
    }

    fn write_ledger(root: &Path, lines: &[String]) {
        std::fs::write(root.join(".bee").join("logs").join("errors.jsonl"), lines.concat()).unwrap();
    }

    fn live(dry_run: bool) -> Opts {
        Opts { json: true, dry_run }
    }

    fn reports(root: &Path) -> Vec<String> {
        std::fs::read_dir(eval_dir(root))
            .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn eval_run_writes_one_report_and_one_audit_row_and_a_second_run_counts_only_later_events() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let old = (0..3).map(|i| ledger_line(&format!("2026-12-10T00:00:0{i}Z"), "bad_flag")).collect::<Vec<_>>();
        write_ledger(&root, &old);
        let (first, written) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(written.as_deref(), Some(".bee/eval/20261213T091530Z.json"));
        assert_eq!(reports(&root), vec!["20261213T091530Z.json".to_string()]);
        assert_eq!(first["events"], 3);
        let on_disk: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".bee/eval/20261213T091530Z.json")).unwrap()).unwrap();
        assert_eq!(on_disk["schema"], "bee-eval-report/1");
        let rows = crate::audit::rows(&root, Some("eval-upkeep"), None);
        assert_eq!(rows.len(), 1);
        let note = rows[0]["note"].as_str().unwrap();
        assert!(note.starts_with("clean ") || note.starts_with("candidates "), "{note}");
        assert!(note.contains(".bee/eval/20261213T091530Z.json"), "{note}");

        let mut more = old.clone();
        more.push(ledger_line("2099-01-01T00:00:00Z", "bad_flag"));
        write_ledger(&root, &more);
        let (second, _) = execute(&root, &live(false), at("2099-01-02T00:00:00Z")).unwrap();
        assert_eq!(second["events"], 1);
        assert_eq!(second["fingerprints"][0]["new"], false);
        assert_eq!(crate::audit::rows(&root, Some("eval-upkeep"), None).len(), 2);
    }

    #[test]
    fn eval_run_dry_run_writes_no_file_and_no_audit_row() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        write_ledger(&root, &[ledger_line("2026-12-10T00:00:00Z", "bad_flag")]);
        let (report, written) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(written, None);
        assert_eq!(report["events"], 1);
        assert!(!eval_dir(&root).exists());
        assert!(!root.join(".bee").join("audit.jsonl").exists());
    }

    #[test]
    fn eval_run_refuses_to_overwrite_a_report_written_in_the_same_second() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let now = at("2026-12-13T09:15:30Z");
        execute(&root, &live(false), now).unwrap();
        let before = std::fs::read_to_string(root.join(".bee/eval/20261213T091530Z.json")).unwrap();
        let err = execute(&root, &live(false), now).unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(std::fs::read_to_string(root.join(".bee/eval/20261213T091530Z.json")).unwrap(), before);
        assert_eq!(crate::audit::rows(&root, Some("eval-upkeep"), None).len(), 1);
    }

    #[test]
    fn eval_run_reads_earlier_reports_and_the_backlog_and_works_with_eval_disabled() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let lines: Vec<String> = (0..3).map(|i| ledger_line(&format!("2026-12-10T00:00:0{i}Z"), "bad_flag")).collect();
        write_ledger(&root, &lines);
        let fp = ErrorEvent::new("2026-12-10T00:00:00Z", Source::CliRefusal, "bad_flag", "cells add").fingerprint;
        std::fs::create_dir_all(eval_dir(&root)).unwrap();
        std::fs::write(
            eval_dir(&root).join("20261201T000000Z.json"),
            json!({"fingerprints": [{"fingerprint": fp}]}).to_string(),
        )
        .unwrap();
        std::fs::write(root.join(".bee").join("config.json"), "{\"eval\":{\"enabled\":false,\"candidate_min_count\":2}}").unwrap();
        let (report, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["fingerprints"][0]["new"], false);
        assert_eq!(report["candidates"], json!([fp]));
        std::fs::write(
            root.join(".bee").join("backlog.jsonl"),
            format!(
                "{}\n",
                json!({"kind": "pbi", "event": "add", "id": "P1", "title": format!("Refusal {fp}"), "cos": "x", "status": "proposed"})
            ),
        )
        .unwrap();
        let (filed, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(filed["fingerprints"][0]["filed"], true, "{filed}");
        assert_eq!(filed["candidates"], json!([]));
    }

    #[test]
    fn eval_run_with_no_error_source_and_no_usage_file_is_clean() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        let (report, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["outcome"], "clean");
        assert_eq!(report["events"], 0);
        assert_eq!(report["fingerprints"], json!([]));
        let note = crate::audit::rows(&root, Some("eval-upkeep"), None)[0]["note"].as_str().unwrap().to_string();
        assert!(note.starts_with("clean "), "{note}");
    }

    #[test]
    fn eval_run_lists_closed_features_from_usage_files() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("usage")).unwrap();
        std::fs::write(root.join(".bee/usage/feat-z.json"), "{\"closed_at\":\"2026-12-12T00:00:00Z\"}").unwrap();
        std::fs::write(root.join(".bee/usage/open.json"), "{}").unwrap();
        let (report, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["closed_features"], json!(["feat-z"]));
    }

    #[test]
    fn eval_run_parses_its_flags_and_leaves_other_verbs_alone() {
        assert_eq!(parse(&args(&[])), Some(Opts { json: false, dry_run: false }));
        assert_eq!(parse(&args(&["--json", "--dry-run"])), Some(Opts { json: true, dry_run: true }));
        assert_eq!(parse(&args(&["--bogus"])), None);
        assert!(try_native(&args(&["report", "errors"]), Instant::now()).is_none());
        assert!(try_native(&args(&["eval", "run", "--bogus"]), Instant::now()).is_none());
    }

    #[test]
    fn eval_run_is_in_the_registry_and_its_help_lists_its_flags() {
        let entry = crate::catalog::entries().iter().find(|e| e.name == "eval.run").expect("eval.run entry");
        assert_eq!(entry.invoke, "bee eval run");
        for flag in ["json", "dry-run"] {
            assert!(entry.properties.contains_key(flag), "{flag}");
        }
        assert!(entry.required.is_empty());
    }

    #[test]
    fn eval_run_twice_in_one_second_with_the_built_binary_never_overwrites_a_report() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        write_ledger(&root, &[ledger_line("2026-12-10T00:00:00Z", "bad_flag")]);
        let run = || {
            std::process::Command::new(crate::test_support::built_bee())
                .args(["eval", "run", "--json"])
                .env_remove("BEE_HERDING_WORKER")
                .current_dir(&root)
                .output()
                .unwrap()
        };
        let first = run();
        assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
        let name = reports(&root).pop().unwrap();
        let before = std::fs::read(eval_dir(&root).join(&name)).unwrap();
        let second = run();
        let files = reports(&root);
        let rows = crate::audit::rows(&root, Some("eval-upkeep"), None).len();
        if second.status.success() {
            assert_eq!(files.len(), 2, "{files:?}");
            assert_eq!(rows, 2);
        } else {
            let out: Value = serde_json::from_slice(&second.stdout).unwrap();
            assert!(out["error"].as_str().unwrap().contains("already exists"), "{out}");
            assert_eq!(files, vec![name.clone()]);
            assert_eq!(rows, 1);
        }
        assert_eq!(std::fs::read(eval_dir(&root).join(&name)).unwrap(), before);
    }

    fn proposal(key: &str, ts: &str, body: proposals::Body) -> ProposalEvent {
        ProposalEvent { schema: "bee-proposal/1".to_string(), ts: ts.to_string(), key: key.to_string(), body }
    }

    fn no_change(key: &str, ts: &str) -> ProposalEvent {
        proposal(key, ts, proposals::Body::NoChange { reason: "noise".to_string(), evidence: Vec::new() })
    }

    fn draft(key: &str, ts: &str) -> ProposalEvent {
        proposal(key, ts, proposals::Body::Draft { reason: "r".to_string(), change: None, evidence: Vec::new(), pbi: None, branch: None })
    }

    fn score(check: &str, ts: &str, passed: bool) -> ScoreRow {
        ScoreRow {
            schema: scores::SCHEMA.to_string(),
            ts: ts.to_string(),
            layer: scores::Layer::L0,
            check: check.to_string(),
            scope: scores::Scope::Cell,
            subject: ts.to_string(),
            feature: None,
            label: if passed { "pass" } else { "fail" }.to_string(),
            score: if passed { 1.0 } else { 0.0 },
            passed,
            reason: String::new(),
            rubric_sha: None,
            model: None,
            run: "r".to_string(),
            calibration: false,
        }
    }

    #[test]
    fn eval_run_a_retired_key_returns_as_a_candidate_when_its_window_count_after_the_retire_reaches_the_minimum() {
        let mut inp = inputs(repeated(4, "bad_flag"));
        inp.min_count = 3;
        let fp = inp.rows[0].fingerprint.clone();
        assert_eq!(build(&inp)["candidates"], json!([fp.clone()]));
        inp.proposals = vec![no_change(&fp, "2026-12-10T00:00:01Z")];
        let quiet = build(&inp);
        assert_eq!(quiet["candidates"], json!([]));
        assert_eq!(quiet["proposals_due"], json!([]));
        inp.rows = repeated(5, "bad_flag");
        let back = build(&inp);
        assert_eq!(back["candidates"], json!([fp.clone()]));
        assert_eq!(back["proposals_due"], json!([{"key": fp, "reason": "threshold", "count": 3}]));
    }

    #[test]
    fn eval_run_an_l0_check_with_failed_rows_at_the_threshold_is_a_candidate_keyed_check() {
        let mut inp = inputs(Vec::new());
        inp.min_count = 3;
        inp.scores = vec![
            score("tests-ran", "2026-12-10T00:00:01Z", false),
            score("tests-ran", "2026-12-10T00:00:02Z", false),
            score("tests-ran", "2026-12-10T00:00:03Z", true),
            score("other", "2026-12-10T00:00:04Z", false),
        ];
        assert_eq!(build(&inp)["candidates"], json!([]));
        inp.scores.push(score("tests-ran", "2026-12-10T00:00:05Z", false));
        let report = build(&inp);
        assert_eq!(report["candidates"], json!(["check:tests-ran"]));
        assert_eq!(report["outcome"], "candidates");
        assert_eq!(report["proposals_due"], json!([{"key": "check:tests-ran", "reason": "threshold", "count": 3}]));
        inp.since = Some(at("2026-12-10T00:00:02Z"));
        assert_eq!(build(&inp)["candidates"], json!([]));
    }

    #[test]
    fn eval_run_proposals_due_lists_filed_keys_without_a_record_and_not_moved_keys_with_the_numbers() {
        let mut inp = inputs(repeated(3, "bad_flag"));
        let fp = inp.rows[0].fingerprint.clone();
        inp.backlog.push(format!("Fix refusal {fp} on cells add"));
        let filed = build(&inp);
        assert_eq!(filed["candidates"], json!([]));
        assert_eq!(filed["proposals_due"], json!([{"key": fp, "reason": "threshold", "count": 3}]));
        inp.proposals = vec![draft(&fp, "2026-12-09T00:00:00Z")];
        assert_eq!(build(&inp)["proposals_due"], json!([]));
        let merged = proposals::Body::Merged { commit: "abc".to_string(), baseline: 4.0 };
        let verdict = proposals::Body::Verdict { verdict: proposals::Verdict::NotMoved, baseline: 4.0, after: 3.5, runs: 600 };
        inp.proposals.push(proposal(&fp, "2026-12-09T01:00:00Z", merged));
        inp.proposals.push(proposal(&fp, "2026-12-09T02:00:00Z", verdict));
        assert_eq!(
            build(&inp)["proposals_due"],
            json!([{"key": fp, "reason": "not_moved", "baseline": 4.0, "after": 3.5, "runs": 600}])
        );
    }

    fn merged_repo(timings: usize, errors: usize) -> (tempfile::TempDir, PathBuf, String) {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), json!({"eval": {"after_merge_min_runs": 10}}).to_string()).unwrap();
        let ledger: Vec<String> = (0..errors).map(|i| ledger_line(&format!("2026-12-11T00:00:0{i}Z"), "bad_flag")).collect();
        write_ledger(&root, &ledger);
        let fp = ErrorEvent::new("2026-12-11T00:00:00Z", Source::CliRefusal, "bad_flag", "cells add").fingerprint;
        let rows: String = (0..timings).map(|i| format!("{{\"ts\":\"2026-12-11T01:00:{i:02}Z\",\"cmd\":\"status\",\"ms\":1,\"ok\":true}}\n")).collect();
        std::fs::write(root.join(".bee").join("logs").join("timings.jsonl"), rows).unwrap();
        proposals::append(&root, &draft(&fp, "2026-12-09T00:00:00Z")).unwrap();
        proposals::append(&root, &proposal(&fp, "2026-12-10T00:00:00Z", proposals::Body::Merged { commit: "abc".to_string(), baseline: 400.0 })).unwrap();
        (repo, root, fp)
    }

    fn proposal_lines(root: &Path) -> usize {
        std::fs::read_to_string(proposals::proposals_path(root)).unwrap_or_default().lines().count()
    }

    #[test]
    fn eval_run_appends_a_moved_verdict_when_the_after_rate_is_at_most_the_ratio_times_the_baseline() {
        let (_repo, root, fp) = merged_repo(10, 1);
        let (report, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["verdicts"], json!([{"key": fp, "verdict": "moved", "baseline": 400.0, "after": 100.0, "runs": 10}]));
        assert_eq!(proposal_lines(&root), 3);
        assert_eq!(proposals::fold(&proposals::read_events(&root))[&fp], proposals::ProposalState::Moved);
        assert_eq!(report["proposals_due"], json!([]));
    }

    #[test]
    fn eval_run_appends_a_not_moved_verdict_and_lists_the_key_in_proposals_due() {
        let (_repo, root, fp) = merged_repo(10, 4);
        let (report, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["verdicts"][0]["verdict"], "not_moved");
        assert_eq!(proposals::fold(&proposals::read_events(&root))[&fp], proposals::ProposalState::NotMoved);
        assert_eq!(report["proposals_due"], json!([{"key": fp, "reason": "not_moved", "baseline": 400.0, "after": 400.0, "runs": 10}]));
        let (again, _) = execute(&root, &live(false), at("2026-12-13T09:15:31Z")).unwrap();
        assert_eq!(again["verdicts"], json!([]));
        assert_eq!(proposal_lines(&root), 3);
    }

    #[test]
    fn eval_run_with_too_few_timing_rows_shows_too_few_runs_and_writes_no_verdict() {
        let (_repo, root, fp) = merged_repo(9, 1);
        let (report, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["verdicts"][0]["verdict"], "too_few_runs");
        assert_eq!(report["verdicts"][0]["runs"], 9);
        assert_eq!(proposal_lines(&root), 2);
        assert!(matches!(proposals::fold(&proposals::read_events(&root))[&fp], proposals::ProposalState::Merged { .. }));
    }

    #[test]
    fn eval_run_dry_run_reports_a_verdict_and_writes_no_verdict_event() {
        let (_repo, root, _) = merged_repo(10, 1);
        let (report, written) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(written, None);
        assert_eq!(report["verdicts"][0]["verdict"], "moved");
        assert_eq!(proposal_lines(&root), 2);
    }

    fn put(root: &Path, relative: &str, body: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn closed_store() -> (tempfile::TempDir, PathBuf) {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        put(&root, ".bee/usage/feat-a.json", "{\"closed_at\":\"2026-12-12T00:00:00Z\"}");
        put(&root, ".bee/usage/feat-old.json", "{\"closed_at\":\"2026-11-01T00:00:00Z\"}");
        let cell = |id: &str, feature: &str| {
            json!({"id": id, "feature": feature, "role": "code", "verify": "cargo test",
                "trace": {"verify_passed": true, "verify_command": "cargo test", "verify_output": "ok"}})
                .to_string()
        };
        put(&root, ".bee/cells/archive/feat-a/c1.json", &cell("c1", "feat-a"));
        put(&root, ".bee/cells/archive/feat-old/c9.json", &cell("c9", "feat-old"));
        put(
            &root,
            ".bee/mailbox/job-1/job.json",
            &json!({"job_id": "job-1", "feature": "feat-a", "role": "code", "cell_id": "c1", "usage": {"total_tokens": 100}}).to_string(),
        );
        put(
            &root,
            ".bee/audit.jsonl",
            "{\"ts\":\"2026-12-05T00:00:00.000Z\",\"kind\":\"eval-upkeep\",\"feature\":\"upkeep\",\"note\":\"clean\"}\n",
        );
        (repo, root)
    }

    fn l0_rows(root: &Path) -> Vec<ScoreRow> {
        scores::read_rows(root)
    }

    fn pairs(rows: &[ScoreRow]) -> BTreeSet<(String, String)> {
        rows.iter().map(|r| (r.check.clone(), r.subject.clone())).collect()
    }

    #[test]
    fn eval_run_appends_l0_rows_for_closed_features_once_per_check_and_subject() {
        let (_repo, root) = closed_store();
        let (first, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        let rows = l0_rows(&root);
        let found = pairs(&rows);
        for pair in [("clean-close", "feat-a"), ("no-flail", "c1"), ("proof-recorded", "c1"), ("tokens-in-band", "job-1")] {
            assert!(found.contains(&(pair.0.to_string(), pair.1.to_string())), "{pair:?} in {found:?}");
        }
        assert!(!found.iter().any(|(_, subject)| subject == "c9" || subject == "feat-old"), "{found:?}");
        assert_eq!(rows.len(), found.len());
        assert!(rows.iter().all(|r| r.run == "20261213T091530Z"));
        assert_eq!(first["scores"]["new_rows"], rows.len());
        assert_eq!(first["scores"]["run"], "20261213T091530Z");
        assert_eq!(first["scores"]["checks"]["proof-recorded"]["pass"], 1);
        let before = std::fs::read_to_string(scores::scores_path(&root)).unwrap();
        let (second, _) = execute(&root, &live(false), at("2026-12-13T09:16:30Z")).unwrap();
        assert_eq!(second["scores"]["new_rows"], 0);
        assert_eq!(std::fs::read_to_string(scores::scores_path(&root)).unwrap(), before);
    }

    #[test]
    fn eval_run_never_scores_a_pair_that_scores_jsonl_already_holds() {
        let (_repo, root) = closed_store();
        backfill(&root, Some(at("2026-12-01T00:00:00Z")), false, at("2026-12-13T09:00:00Z")).unwrap();
        let held = l0_rows(&root).len();
        assert!(held > 0);
        let (report, _) = execute(&root, &live(false), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["scores"]["new_rows"], 0);
        assert_eq!(l0_rows(&root).len(), held);
    }

    #[test]
    fn eval_run_dry_run_reports_scores_and_writes_no_score_row() {
        let (_repo, root) = closed_store();
        let (report, written) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(written, None);
        assert!(report["scores"]["new_rows"].as_u64().unwrap() > 0);
        assert!(!scores::scores_path(&root).exists());
    }

    #[test]
    fn eval_run_refused_same_second_report_writes_no_score_row() {
        let (_repo, root) = closed_store();
        let now = at("2026-12-13T09:15:30Z");
        execute(&root, &live(false), now).unwrap();
        std::fs::remove_file(scores::scores_path(&root)).unwrap();
        assert!(execute(&root, &live(false), now).is_err());
        assert!(!scores::scores_path(&root).exists());
    }

    #[test]
    fn eval_backfill_scores_features_closed_since_the_timestamp_under_a_backfill_run() {
        let (_repo, root) = closed_store();
        let out = backfill(&root, Some(at("2026-12-01T00:00:00Z")), false, at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(out["schema"], "bee-eval-backfill/1");
        assert_eq!(out["features"], json!(["feat-a"]));
        assert_eq!(out["scores"]["run"], "backfill-20261213T091530Z");
        let rows = l0_rows(&root);
        assert!(!rows.is_empty() && rows.iter().all(|r| r.run == "backfill-20261213T091530Z"));
        let again = backfill(&root, Some(at("2026-12-01T00:00:00Z")), false, at("2026-12-13T09:16:30Z")).unwrap();
        assert_eq!(again["scores"]["new_rows"], 0);
        assert_eq!(l0_rows(&root).len(), rows.len());
        let wide = backfill(&root, Some(at("2026-10-01T00:00:00Z")), false, at("2026-12-13T09:17:30Z")).unwrap();
        assert_eq!(wide["features"], json!(["feat-a", "feat-old"]));
        assert!(pairs(&l0_rows(&root)).contains(&("proof-recorded".to_string(), "c9".to_string())));
    }

    #[test]
    fn eval_backfill_dry_run_writes_nothing_and_writes_no_report_or_audit_row() {
        let (_repo, root) = closed_store();
        let out = backfill(&root, Some(at("2026-12-01T00:00:00Z")), true, at("2026-12-13T09:15:30Z")).unwrap();
        assert!(out["scores"]["new_rows"].as_u64().unwrap() > 0);
        assert_eq!(out["dry_run"], true);
        assert!(!scores::scores_path(&root).exists());
        backfill(&root, Some(at("2026-12-01T00:00:00Z")), false, at("2026-12-13T09:15:30Z")).unwrap();
        assert!(!eval_dir(&root).exists());
        assert_eq!(crate::audit::rows(&root, Some("eval-upkeep"), None).len(), 1);
    }

    #[test]
    fn eval_backfill_without_since_scores_every_closed_feature() {
        let (_repo, root) = closed_store();
        let out = backfill(&root, None, true, at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(out["features"], json!(["feat-a", "feat-old"]));
        assert_eq!(out["since"], Value::Null);
    }

    #[test]
    fn eval_backfill_parses_its_flags_and_refuses_a_missing_since() {
        let opts = parse_backfill(&args(&["--since", "2026-12-01T00:00:00Z", "--dry-run", "--json"])).unwrap();
        assert!(opts.json && opts.dry_run);
        assert_eq!(opts.since.as_deref(), Some("2026-12-01T00:00:00Z"));
        assert!(parse_backfill(&args(&["--bogus"])).is_none());
        assert!(parse_backfill(&args(&["--since"])).is_none());
        assert!(parse_backfill(&args(&[])).unwrap().since.is_none());
        assert!(try_native(&args(&["eval", "backfill", "--bogus"]), Instant::now()).is_none());
    }

    #[test]
    fn eval_backfill_with_the_built_binary_refuses_a_bad_since_and_writes_nothing() {
        let repo = onboarded_repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        for extra in [vec!["--since", "yesterday"]] {
            let out = std::process::Command::new(crate::test_support::built_bee())
                .args(["eval", "backfill", "--json"])
                .args(&extra)
                .env_remove("BEE_HERDING_WORKER")
                .current_dir(&root)
                .output()
                .unwrap();
            assert!(!out.status.success());
            let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert!(doc["error"].as_str().unwrap().contains("--since"), "{doc}");
        }
        assert!(!scores::scores_path(&root).exists());
    }

    const SCORER: &str = "---\nid: test-quality\nscope: [code]\nlabels:\n  - value: good\n    description: d\n    score: 1\n  - value: bad\n    description: d\n    score: 0\n  - value: insufficient_evidence\n    description: d\n    score: 1\npassing_score: 1\nsampling_rate: 1\nself_improvement: false\n---\nbody\n";

    fn calibrate(root: &Path) {
        let scorer = scores::Scorer::parse(SCORER.as_bytes()).unwrap();
        for i in 0..20 {
            let cell = format!("cal-{i}");
            let row = scores::calibration_row(&scorer, &cell, "good", "leader", "t").unwrap();
            scores::append_calibration(root, "test-quality", &row).unwrap();
            let l1 = scores::l1_row(
                &scorer,
                &scores::L1Input { subject: &cell, label: "good", reason: "r", model: "m", run: "cal", calibration: true, ts: "t" },
            )
            .unwrap();
            scores::append(root, &l1).unwrap();
        }
    }

    fn scorer_entry(report: &Value) -> Value {
        report["l1"]["scorers"].as_array().unwrap().iter().find(|s| s["id"] == "test-quality").unwrap().clone()
    }

    #[test]
    fn eval_run_l1_block_lists_each_scorer_with_sha_status_and_an_empty_sample_until_calibrated() {
        let (_repo, root) = closed_store();
        put(&root, ".bee/scorers/test-quality.md", SCORER);
        put(&root, ".bee/scorers/broken.md", "no front matter");
        let (report, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        let entry = scorer_entry(&report);
        assert_eq!(entry["status"], "uncalibrated");
        assert_eq!(entry["rubric_sha"].as_str().unwrap().len(), 12);
        assert_eq!(entry["sample"], json!([]));
        let broken = report["l1"]["scorers"].as_array().unwrap().iter().find(|s| s["id"] == "broken").unwrap();
        assert_eq!(broken["status"], "invalid");
        assert!(broken["error"].is_string());
    }

    #[test]
    fn eval_run_l1_sample_lists_window_cells_once_calibrated_and_allowed_and_is_stable() {
        let (_repo, root) = closed_store();
        put(&root, ".bee/scorers/test-quality.md", SCORER);
        calibrate(&root);
        let (first, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        let entry = scorer_entry(&first);
        assert_eq!(entry["status"], "calibrated");
        assert_eq!(entry["sample"], json!([{"cell": "c1", "feature": "feat-a", "role": "code"}]));
        let (second, _) = execute(&root, &live(true), at("2026-12-13T09:16:30Z")).unwrap();
        assert_eq!(scorer_entry(&second)["sample"], entry["sample"]);
    }

    #[test]
    fn eval_run_l1_sample_is_empty_while_the_l1_bound_is_closed() {
        let (_repo, root) = closed_store();
        put(&root, ".bee/scorers/test-quality.md", SCORER);
        calibrate(&root);
        crate::audit::append(&root, "eval-l1", "upkeep", None, "scored", "test", None).unwrap();
        let (report, _) = execute(&root, &live(true), at("2026-12-13T09:15:30Z")).unwrap();
        assert_eq!(report["l1"]["allowed"], false);
        let entry = scorer_entry(&report);
        assert_eq!(entry["status"], "calibrated");
        assert_eq!(entry["sample"], json!([]));
    }

    #[test]
    fn eval_backfill_is_in_the_registry_and_its_help_lists_its_flags() {
        let entry = crate::catalog::entries().iter().find(|e| e.name == "eval.backfill").expect("eval.backfill entry");
        assert_eq!(entry.invoke, "bee eval backfill");
        for flag in ["since", "json", "dry-run"] {
            assert!(entry.properties.contains_key(flag), "{flag}");
        }
        assert!(entry.required.is_empty());
    }

    #[test]
    fn eval_run_proposal_no_change_key_stays_out_with_nine_later_events_and_returns_with_ten() {
        let mut inp = inputs(repeated(10, "bad_flag"));
        inp.min_count = 10;
        let fp = inp.rows[0].fingerprint.clone();
        assert_eq!(build(&inp)["candidates"], json!([fp.clone()]));
        inp.proposals = vec![no_change(&fp, "2026-12-10T00:00:09.500Z")];
        assert_eq!(build(&inp)["candidates"], json!([]));
        inp.rows = repeated(19, "bad_flag");
        let nine = build(&inp);
        assert_eq!(nine["candidates"], json!([]));
        assert_eq!(nine["proposals_due"], json!([]));
        inp.rows = repeated(20, "bad_flag");
        let ten = build(&inp);
        assert_eq!(ten["candidates"], json!([fp.clone()]));
        assert_eq!(ten["proposals_due"], json!([{"key": fp, "reason": "threshold", "count": 10}]));
    }

    struct Cycle {
        _repo: tempfile::TempDir,
        root: PathBuf,
        fp: String,
        before: Vec<String>,
        old_timings: String,
    }

    impl Cycle {
        fn bee(&self, words: &[&str]) -> (bool, Value) {
            let out = std::process::Command::new(crate::test_support::built_bee())
                .args(words)
                .env_remove("BEE_HERDING_WORKER")
                .current_dir(&self.root)
                .output()
                .unwrap();
            let doc = serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|e| panic!("bee {words:?}: {e}\n{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
            (out.status.success(), doc)
        }

        fn git(&self, args: &[&str], date: &str) {
            let status = std::process::Command::new("git")
                .current_dir(&self.root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .env("GIT_COMMITTER_DATE", date)
                .env("GIT_AUTHOR_DATE", date)
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        }

        fn after_merge(&self, merged_at: &str, timings: usize, errors: usize) {
            let mut ledger = self.before.clone();
            ledger.extend((0..errors).map(|_| ledger_line(merged_at, "bad_flag")));
            write_ledger(&self.root, &ledger);
            let rows: String = (0..timings).map(|_| format!("{{\"ts\":\"{merged_at}\",\"cmd\":\"status\",\"ms\":1,\"ok\":true}}\n")).collect();
            std::fs::write(self.root.join(".bee").join("logs").join("timings.jsonl"), format!("{}{rows}", self.old_timings)).unwrap();
        }

        fn state(&self) -> String {
            let (ok, doc) = self.bee(&["eval", "proposal", "list", "--json"]);
            assert!(ok, "{doc}");
            let entry = doc["proposals"].as_array().unwrap().iter().find(|p| p["key"] == json!(self.fp)).cloned().unwrap();
            entry["state"].as_str().unwrap().to_string()
        }
    }

    fn cycle_to_merged() -> (Cycle, String) {
        let repo = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(repo.path()).unwrap();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        std::fs::write(root.join(".bee").join("config.json"), json!({"eval": {"after_merge_min_runs": 10}}).to_string()).unwrap();
        let committed = Utc::now() - chrono::Duration::hours(1);
        let earlier = stamp_text(committed - chrono::Duration::hours(1));
        let before: Vec<String> = (0..10).map(|_| ledger_line(&earlier, "bad_flag")).collect();
        let old_timings: String = (0..10).map(|_| format!("{{\"ts\":\"{earlier}\",\"cmd\":\"status\",\"ms\":1,\"ok\":true}}\n")).collect();
        let fp = ErrorEvent::new(&earlier, Source::CliRefusal, "bad_flag", "cells add").fingerprint;
        let cycle = Cycle { _repo: repo, root, fp: fp.clone(), before, old_timings };
        write_ledger(&cycle.root, &cycle.before);
        std::fs::write(cycle.root.join(".bee").join("logs").join("timings.jsonl"), &cycle.old_timings).unwrap();
        cycle.git(&["init", "-q"], &stamp_text(committed));

        let (ok, first) = cycle.bee(&["eval", "run", "--dry-run", "--json"]);
        assert!(ok, "{first}");
        assert_eq!(first["candidates"], json!([fp.clone()]));
        assert_eq!(first["proposals_due"], json!([{"key": fp.clone(), "reason": "threshold", "count": 10}]));

        let (ok, drafted) = cycle.bee(&["eval", "proposal", "add", "--key", &fp, "--outcome", "draft", "--reason", "cells add refuses a valid flag", "--json"]);
        assert!(ok, "{drafted}");
        assert_eq!(cycle.state(), "drafted");
        let (ok, after_draft) = cycle.bee(&["eval", "run", "--dry-run", "--json"]);
        assert!(ok, "{after_draft}");
        assert_eq!(after_draft["proposals_due"], json!([]));

        cycle.git(&["commit", "-q", "--allow-empty", "-m", "fix"], &stamp_text(committed));
        let (ok, merged) = cycle.bee(&["eval", "proposal", "merged", "--key", &fp, "--commit", "HEAD", "--json"]);
        assert!(ok, "{merged}");
        assert_eq!(merged["kind"], "merged");
        assert_eq!(merged["baseline"], json!(1000));
        assert_eq!(cycle.state(), "merged");
        let merged_at = merged["ts"].as_str().unwrap().to_string();
        (cycle, merged_at)
    }

    #[test]
    fn eval_run_proposal_full_cycle_with_the_built_binary_gives_too_few_runs_then_moved() {
        let (cycle, merged_at) = cycle_to_merged();
        cycle.after_merge(&merged_at, 9, 0);
        let lines = proposal_lines(&cycle.root);
        let (ok, few) = cycle.bee(&["eval", "run", "--json"]);
        assert!(ok, "{few}");
        assert_eq!(few["verdicts"], json!([{"key": cycle.fp.clone(), "verdict": "too_few_runs", "baseline": 1000, "after": 0, "runs": 9}]));
        assert_eq!(proposal_lines(&cycle.root), lines);
        assert_eq!(cycle.state(), "merged");

        std::thread::sleep(std::time::Duration::from_millis(1100));
        cycle.after_merge(&merged_at, 10, 1);
        let (ok, moved) = cycle.bee(&["eval", "run", "--json"]);
        assert!(ok, "{moved}");
        assert_eq!(moved["verdicts"], json!([{"key": cycle.fp.clone(), "verdict": "moved", "baseline": 1000, "after": 100, "runs": 10}]));
        assert_eq!(moved["proposals_due"], json!([]));
        assert_eq!(proposal_lines(&cycle.root), lines + 1);
        assert_eq!(cycle.state(), "moved");
    }

    #[test]
    fn eval_run_proposal_full_cycle_with_the_built_binary_gives_not_moved_at_the_same_rate_and_puts_the_key_back_in_proposals_due() {
        let (cycle, merged_at) = cycle_to_merged();
        cycle.after_merge(&merged_at, 10, 10);
        let lines = proposal_lines(&cycle.root);
        let (ok, report) = cycle.bee(&["eval", "run", "--json"]);
        assert!(ok, "{report}");
        assert_eq!(report["verdicts"], json!([{"key": cycle.fp.clone(), "verdict": "not_moved", "baseline": 1000, "after": 1000, "runs": 10}]));
        assert_eq!(
            report["proposals_due"],
            json!([{"key": cycle.fp.clone(), "reason": "not_moved", "baseline": 1000, "after": 1000, "runs": 10}])
        );
        assert_eq!(proposal_lines(&cycle.root), lines + 1);
        assert_eq!(cycle.state(), "not_moved");
    }
}
