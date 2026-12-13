use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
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
const SCHEMA: &str = "bee-eval-report/1";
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
    let candidates: Vec<Value> = fingerprints
        .iter()
        .filter(|(count, _, filed)| *count >= inputs.min_count && !filed)
        .map(|(_, entry, _)| entry["fingerprint"].clone())
        .collect();
    let refusals: Vec<&&Row> = rows.iter().filter(|r| r.source == CLI_REFUSAL).collect();
    let classified = refusals.iter().filter(|r| r.code != crate::errors::UNCLASSIFIED).count();
    let featured = refusals.iter().filter(|r| r.feature.is_some()).count();
    let mut closed: Vec<&str> =
        inputs.closed.iter().filter(|(at, _)| inputs.since.is_none_or(|s| *at > s)).map(|(_, f)| f.as_str()).collect();
    closed.sort();
    json!({
        "schema": SCHEMA,
        "ts": stamp_text(inputs.until),
        "outcome": if candidates.is_empty() { "clean" } else { "candidates" },
        "window": {"since": inputs.since.map(stamp_text), "until": stamp_text(inputs.until)},
        "events": rows.len(),
        "fingerprints": fingerprints.into_iter().map(|(_, entry, _)| entry).collect::<Vec<_>>(),
        "candidates": candidates,
        "closed_features": closed,
        "p0b": {
            "cli_refusals": refusals.len(),
            "classified_share": share(classified, refusals.len()),
            "feature_share": share(featured, refusals.len()),
        },
        "l1": inputs.l1,
    })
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

fn gather(root: &Path, now: Stamp) -> Inputs {
    let cfg = EvalConfig::read(root);
    Inputs {
        rows: error_rows(root),
        since: last_run_at(root),
        until: now,
        earlier: earlier_fingerprints(root),
        backlog: backlog_texts(root),
        closed: closed_features(root),
        min_count: cfg.candidate_min_count,
        l1: eval_l1(root, &cfg),
    }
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
    let report = build(&gather(root, now));
    if opts.dry_run {
        return Ok((report, None));
    }
    let relative = write_report(root, &report, now)?;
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
    lines.push(match written {
        Some(path) => format!("report: {path}"),
        None => "dry run: nothing written".to_string(),
    });
    lines.join("\n")
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "eval" || args.get(1)?.to_str()? != "run" {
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
    match execute(&root, opts, Utc::now()) {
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
        Err(why) => {
            if opts.json {
                let mut doc = Map::new();
                doc.insert("error".into(), json!(why));
                println!("{}", jsjson::stringify_pretty(&Value::Object(doc)));
            } else {
                eprintln!("bee {CMD}: {why}");
            }
            ExitCode::FAILURE
        }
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
}
