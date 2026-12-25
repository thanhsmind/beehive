use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::scores::{self, Layer, ScoreRow, Scope};
use crate::verbs::report_outcomes::{find_cell_files, parse_since};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const CMD: &str = "report scores";
const DEFAULT_WINDOW: &str = "7d";
const WINDOW_COUNT: i64 = 4;
const MIN_RUNS: usize = 10;
const TOO_FEW: &str = "too few runs";
const NO_SCORES: &str = "no scores recorded";
const SCHEMA: &str = "bee-report-scores/1";

type Stamp = DateTime<Utc>;

#[derive(Debug, PartialEq)]
struct Opts {
    json: bool,
    window: String,
}

fn parse(tokens: &[OsString]) -> Option<Opts> {
    let mut words = Vec::new();
    for token in tokens {
        let text = token.to_str()?;
        match text.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => {
                words.push(flag.to_string());
                words.push(value.to_string());
            }
            _ => words.push(text.to_string()),
        }
    }
    let mut opts = Opts { json: false, window: DEFAULT_WINDOW.to_string() };
    let mut i = 0;
    while i < words.len() {
        match words[i].as_str() {
            "--json" => opts.json = true,
            "--window" => {
                i += 1;
                opts.window = words.get(i)?.clone();
            }
            _ => return None,
        }
        i += 1;
    }
    Some(opts)
}

fn window_length(text: &str, now: Stamp) -> Option<Duration> {
    let length = now - parse_since(text, now)?;
    (length > Duration::zero()).then_some(length)
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Tally {
    runs: usize,
    passed: usize,
    failed: usize,
    insufficient: usize,
}

impl Tally {
    fn add(&mut self, row: &ScoreRow) {
        self.runs += 1;
        if row.label == scores::INSUFFICIENT {
            self.insufficient += 1;
        } else if row.passed {
            self.passed += 1;
        } else {
            self.failed += 1;
        }
    }

    fn counted(&self) -> usize {
        self.passed + self.failed
    }

    fn rate(&self) -> Option<f64> {
        (self.counted() >= MIN_RUNS).then_some(self.passed as f64 / self.counted() as f64)
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Agreement {
    bad_scored: usize,
    bad_failing: usize,
    other_scored: usize,
    other_passing: usize,
}

impl Agreement {
    fn agreed(&self) -> usize {
        self.bad_failing + self.other_passing
    }

    fn total(&self) -> usize {
        self.bad_scored + self.other_scored
    }

    fn share(&self) -> Option<f64> {
        (self.total() > 0).then_some(self.agreed() as f64 / self.total() as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Span {
    from: Stamp,
    to: Stamp,
    tally: Tally,
}

#[derive(Debug, Clone, PartialEq)]
struct Entry {
    layer: Layer,
    check: String,
    scope: Scope,
    total: Tally,
    spans: Vec<Span>,
    agreement: Option<Agreement>,
}

#[derive(Debug, Default, PartialEq)]
struct Report {
    window: String,
    entries: Vec<Entry>,
}

fn layer_word(layer: Layer) -> &'static str {
    match layer {
        Layer::L0 => "L0",
        Layer::L1 => "L1",
    }
}

fn scope_word(scope: Scope) -> &'static str {
    match scope {
        Scope::Cell => "cell",
        Scope::Feature => "feature",
        Scope::Session => "session",
        Scope::Job => "job",
    }
}

fn stamp_of(row: &ScoreRow) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(&row.ts).ok().map(|d| d.with_timezone(&Utc))
}

fn agreement_of(rows: &[&ScoreRow], known_bad: &BTreeMap<String, bool>) -> Agreement {
    let mut latest: BTreeMap<&str, &ScoreRow> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.label != scores::INSUFFICIENT) {
        let newer = latest.get(row.subject.as_str()).is_none_or(|old| row.ts >= old.ts);
        if newer {
            latest.insert(row.subject.as_str(), row);
        }
    }
    let mut out = Agreement::default();
    for (subject, row) in latest {
        match known_bad.get(subject) {
            Some(true) => {
                out.bad_scored += 1;
                out.bad_failing += usize::from(!row.passed);
            }
            Some(false) => {
                out.other_scored += 1;
                out.other_passing += usize::from(row.passed);
            }
            None => {}
        }
    }
    out
}

fn build(rows: &[ScoreRow], known_bad: &BTreeMap<String, bool>, window: Duration, label: &str, now: Stamp) -> Report {
    let mut groups: BTreeMap<(&'static str, &str), Vec<&ScoreRow>> = BTreeMap::new();
    for row in rows.iter().filter(|r| !r.calibration) {
        groups.entry((layer_word(row.layer), row.check.as_str())).or_default().push(row);
    }
    let mut entries = Vec::new();
    for group in groups.into_values() {
        let first = group[0];
        let mut total = Tally::default();
        group.iter().for_each(|r| total.add(r));
        let spans = (0..WINDOW_COUNT)
            .map(|i| {
                let to = now - window * i as i32;
                let from = to - window;
                let mut tally = Tally::default();
                group.iter().filter(|r| stamp_of(r).is_some_and(|at| at > from && at <= to)).for_each(|r| tally.add(r));
                Span { from, to, tally }
            })
            .collect();
        let cell_scoped = group.iter().all(|r| r.scope == Scope::Cell);
        entries.push(Entry {
            layer: first.layer,
            check: first.check.clone(),
            scope: first.scope,
            total,
            spans,
            agreement: cell_scoped.then(|| agreement_of(&group, known_bad)),
        });
    }
    Report { window: label.to_string(), entries }
}

fn percent(rate: Option<f64>) -> String {
    rate.map_or_else(|| TOO_FEW.to_string(), |r| format!("{:.1}%", r * 100.0))
}

fn render_text(report: &Report) -> String {
    if report.entries.is_empty() {
        return format!("bee {CMD}: {NO_SCORES}");
    }
    let mut lines = vec![format!("bee {CMD}: window {}", report.window)];
    for e in &report.entries {
        lines.push(format!(
            "{} {} ({}): runs {}, passed {}, failed {}, insufficient {}, pass rate {}",
            layer_word(e.layer),
            e.check,
            scope_word(e.scope),
            e.total.runs,
            e.total.passed,
            e.total.failed,
            e.total.insufficient,
            percent(e.total.rate()),
        ));
        let spans: Vec<String> = e.spans.iter().map(|s| format!("{} (n={})", percent(s.tally.rate()), s.tally.counted())).collect();
        lines.push(format!("  last {WINDOW_COUNT} windows, newest first: {}", spans.join(", ")));
        if let Some(a) = &e.agreement {
            let share = a.share().map_or_else(|| "no cells to compare".to_string(), |s| format!("{:.1}%", s * 100.0));
            lines.push(format!(
                "  agreement with known rework: known-bad cells scored failing {}/{}, other cells scored passing {}/{}, agreed {}/{} ({})",
                a.bad_failing,
                a.bad_scored,
                a.other_passing,
                a.other_scored,
                a.agreed(),
                a.total(),
                share,
            ));
        }
    }
    lines.join("\n")
}

fn tally_json(t: &Tally) -> Value {
    json!({
        "runs": t.runs,
        "passed": t.passed,
        "failed": t.failed,
        "insufficient": t.insufficient,
        "pass_rate": t.rate(),
        "too_few_runs": t.rate().is_none(),
    })
}

fn render_json(report: &Report) -> Value {
    let scores: Vec<Value> = report
        .entries
        .iter()
        .map(|e| {
            let mut out = tally_json(&e.total);
            let map = out.as_object_mut().expect("tally is an object");
            map.insert("layer".into(), json!(layer_word(e.layer)));
            map.insert("check".into(), json!(e.check));
            map.insert("scope".into(), json!(scope_word(e.scope)));
            let windows: Vec<Value> = e
                .spans
                .iter()
                .map(|s| {
                    let mut w = tally_json(&s.tally);
                    let m = w.as_object_mut().expect("tally is an object");
                    m.insert("from".into(), json!(s.from.to_rfc3339()));
                    m.insert("to".into(), json!(s.to.to_rfc3339()));
                    w
                })
                .collect();
            map.insert("windows".into(), json!(windows));
            let agreement = e.agreement.as_ref().map(|a| {
                json!({
                    "known_bad_scored": a.bad_scored,
                    "known_bad_failing": a.bad_failing,
                    "other_scored": a.other_scored,
                    "other_passing": a.other_passing,
                    "agreed": a.agreed(),
                    "total": a.total(),
                    "share": a.share(),
                })
            });
            map.insert("agreement".into(), json!(agreement));
            out
        })
        .collect();
    json!({
        "schema": SCHEMA,
        "window": report.window,
        "recorded": !scores.is_empty(),
        "message": if scores.is_empty() { Some(NO_SCORES) } else { None },
        "scores": scores,
    })
}

fn known_bad_cells(root: &Path) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    for path in find_cell_files(root) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(cell) = serde_json::from_str::<Value>(&text) else { continue };
        let Some(id) = cell.get("id").and_then(Value::as_str) else { continue };
        let trace = cell.get("trace");
        let revised = trace
            .and_then(|t| t.get("semantic_judge"))
            .and_then(Value::as_array)
            .is_some_and(|judges| judges.iter().any(|j| j.get("verdict").and_then(Value::as_str) == Some("NEEDS_REVISION")));
        let reworked = trace.and_then(|t| t.get("reopened_for_rework")).is_some_and(|v| match v {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::String(s) => !s.is_empty(),
            _ => true,
        });
        out.insert(id.to_string(), revised || reworked);
    }
    out
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "report" || args.get(1)?.to_str()? != "scores" {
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
    let now = Utc::now();
    let Some(window) = window_length(&opts.window, now) else {
        eprintln!("bee {CMD}: --window needs a duration such as 7d or 48h");
        return ExitCode::FAILURE;
    };
    let root = roots.main_root();
    let report = build(&scores::read_rows(&root), &known_bad_cells(&root), window, &opts.window, now);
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
    use crate::scores::SCHEMA as ROW_SCHEMA;

    fn now() -> Stamp {
        DateTime::parse_from_rfc3339("2026-12-13T12:00:00Z").unwrap().with_timezone(&Utc)
    }

    fn args(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    fn score(layer: Layer, check: &str, scope: Scope, subject: &str, label: &str, passed: bool, ts: &str) -> ScoreRow {
        ScoreRow {
            schema: ROW_SCHEMA.to_string(),
            ts: ts.to_string(),
            layer,
            check: check.to_string(),
            scope,
            subject: subject.to_string(),
            feature: None,
            label: label.to_string(),
            score: if passed { 1.0 } else { 0.0 },
            passed,
            reason: "r".to_string(),
            rubric_sha: None,
            model: None,
            run: "run".to_string(),
            calibration: false,
        }
    }

    fn l0(check: &str, scope: Scope, subject: &str, passed: bool, ts: &str) -> ScoreRow {
        let label = if passed { "pass" } else { "fail" };
        score(Layer::L0, check, scope, subject, label, passed, ts)
    }

    fn gap(check: &str, subject: &str, ts: &str) -> ScoreRow {
        score(Layer::L0, check, Scope::Cell, subject, scores::INSUFFICIENT, false, ts)
    }

    fn week() -> Duration {
        Duration::days(7)
    }

    fn report_of(rows: &[ScoreRow], bad: &BTreeMap<String, bool>) -> Report {
        build(rows, bad, week(), "7d", now())
    }

    fn only(report: &Report) -> &Entry {
        assert_eq!(report.entries.len(), 1);
        &report.entries[0]
    }

    fn many(check: &str, passed: usize, failed: usize) -> Vec<ScoreRow> {
        let mut rows = Vec::new();
        for i in 0..passed {
            rows.push(l0(check, Scope::Cell, &format!("p{i}"), true, "2026-12-12T00:00:00Z"));
        }
        for i in 0..failed {
            rows.push(l0(check, Scope::Cell, &format!("f{i}"), false, "2026-12-12T00:00:00Z"));
        }
        rows
    }

    #[test]
    fn report_scores_counts_runs_passed_failed_and_insufficient_per_check_with_insufficient_out_of_the_rate() {
        let mut rows = many("no-flail", 9, 3);
        rows.extend((0..5).map(|i| gap("no-flail", &format!("g{i}"), "2026-12-12T00:00:00Z")));
        rows.extend(many("proof-recorded", 1, 0));
        let report = report_of(&rows, &BTreeMap::new());
        assert_eq!(report.entries.len(), 2);
        let flail = report.entries.iter().find(|e| e.check == "no-flail").unwrap();
        assert_eq!(flail.layer, Layer::L0);
        assert_eq!(flail.total, Tally { runs: 17, passed: 9, failed: 3, insufficient: 5 });
        assert_eq!(flail.total.rate(), Some(0.75));
        let text = render_text(&report);
        assert!(text.contains("L0 no-flail (cell): runs 17, passed 9, failed 3, insufficient 5, pass rate 75.0%"), "{text}");
        let doc = render_json(&report);
        let item = doc["scores"].as_array().unwrap().iter().find(|s| s["check"] == "no-flail").unwrap();
        assert_eq!(item["layer"], "L0");
        assert_eq!(item["runs"], 17);
        assert_eq!(item["insufficient"], 5);
        assert_eq!(item["pass_rate"], 0.75);
    }

    #[test]
    fn report_scores_prints_too_few_runs_and_no_percentage_under_ten_counted_runs() {
        let mut rows = many("no-flail", 6, 3);
        rows.extend((0..8).map(|i| gap("no-flail", &format!("g{i}"), "2026-12-12T00:00:00Z")));
        let report = report_of(&rows, &BTreeMap::new());
        let e = only(&report);
        assert_eq!(e.total.counted(), 9);
        assert_eq!(e.total.rate(), None);
        let text = render_text(&report);
        let line = text.lines().find(|l| l.starts_with("L0 no-flail")).unwrap();
        assert!(line.ends_with("pass rate too few runs"), "{line}");
        assert!(!line.contains('%'), "{line}");
        let doc = render_json(&report);
        assert_eq!(doc["scores"][0]["pass_rate"], Value::Null);
        assert_eq!(doc["scores"][0]["too_few_runs"], true);
    }

    #[test]
    fn report_scores_prints_the_rate_at_exactly_ten_counted_runs() {
        let report = report_of(&many("no-flail", 7, 3), &BTreeMap::new());
        assert_eq!(only(&report).total.rate(), Some(0.7));
    }

    #[test]
    fn report_scores_prints_the_pass_rate_in_each_of_the_last_four_windows() {
        let mut rows = Vec::new();
        let stamps = ["2026-12-12T00:00:00Z", "2026-12-05T00:00:00Z", "2026-11-28T00:00:00Z", "2026-11-21T00:00:00Z"];
        for (i, ts) in stamps.iter().enumerate() {
            for n in 0..10 {
                rows.push(l0("no-flail", Scope::Cell, &format!("w{i}-{n}"), n < 10 - 2 * i, ts));
            }
        }
        rows.push(l0("no-flail", Scope::Cell, "old", false, "2026-10-01T00:00:00Z"));
        let report = report_of(&rows, &BTreeMap::new());
        let e = only(&report);
        let rates: Vec<Option<f64>> = e.spans.iter().map(|s| s.tally.rate()).collect();
        assert_eq!(rates, vec![Some(1.0), Some(0.8), Some(0.6), Some(0.4)]);
        assert_eq!(e.total.runs, 41);
        let text = render_text(&report);
        assert!(text.contains("last 4 windows, newest first: 100.0% (n=10), 80.0% (n=10), 60.0% (n=10), 40.0% (n=10)"), "{text}");
        let doc = render_json(&report);
        let windows = doc["scores"][0]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 4);
        assert_eq!(windows[1]["pass_rate"], 0.8);
    }

    #[test]
    fn report_scores_window_with_fewer_than_ten_counted_runs_prints_too_few_runs() {
        let rows = many("no-flail", 3, 1);
        let report = report_of(&rows, &BTreeMap::new());
        let e = only(&report);
        assert_eq!(e.spans[0].tally.counted(), 4);
        assert_eq!(e.spans[0].tally.rate(), None);
        assert!(render_text(&report).contains(&format!("{TOO_FEW} (n=4)")));
    }

    #[test]
    fn report_scores_window_flag_sets_the_window_length() {
        let rows = vec![l0("no-flail", Scope::Cell, "a", true, "2026-12-13T11:00:00Z"), l0("no-flail", Scope::Cell, "b", true, "2026-12-13T09:30:00Z")];
        let report = build(&rows, &BTreeMap::new(), Duration::hours(2), "2h", now());
        let e = only(&report);
        let runs: Vec<usize> = e.spans.iter().map(|s| s.tally.runs).collect();
        assert_eq!(runs, vec![1, 1, 0, 0]);
        let in_three = build(&rows, &BTreeMap::new(), Duration::hours(3), "3h", now());
        assert_eq!(only(&in_three).spans[0].tally.runs, 2);
    }

    fn bad_map(pairs: &[(&str, bool)]) -> BTreeMap<String, bool> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn report_scores_agreement_counts_known_bad_cells_failing_and_other_cells_passing() {
        let rows = vec![
            l0("proof-recorded", Scope::Cell, "bad-fail", false, "2026-12-12T00:00:00Z"),
            l0("proof-recorded", Scope::Cell, "bad-pass", true, "2026-12-12T00:00:00Z"),
            l0("proof-recorded", Scope::Cell, "ok-pass", true, "2026-12-12T00:00:00Z"),
            l0("proof-recorded", Scope::Cell, "ok-pass2", true, "2026-12-12T00:00:00Z"),
            l0("proof-recorded", Scope::Cell, "ok-fail", false, "2026-12-12T00:00:00Z"),
            gap("proof-recorded", "bad-gap", "2026-12-12T00:00:00Z"),
            l0("proof-recorded", Scope::Cell, "not-in-store", false, "2026-12-12T00:00:00Z"),
        ];
        let known = bad_map(&[("bad-fail", true), ("bad-pass", true), ("bad-gap", true), ("ok-pass", false), ("ok-pass2", false), ("ok-fail", false)]);
        let report = report_of(&rows, &known);
        let a = only(&report).agreement.clone().expect("cell scope has agreement");
        assert_eq!(a, Agreement { bad_scored: 2, bad_failing: 1, other_scored: 3, other_passing: 2 });
        assert_eq!(a.agreed(), 3);
        assert_eq!(a.share(), Some(0.6));
        let text = render_text(&report);
        assert!(text.contains("known-bad cells scored failing 1/2, other cells scored passing 2/3, agreed 3/5 (60.0%)"), "{text}");
        let doc = render_json(&report);
        let agreement = &doc["scores"][0]["agreement"];
        assert_eq!(agreement["known_bad_failing"], 1);
        assert_eq!(agreement["other_passing"], 2);
        assert_eq!(agreement["share"], 0.6);
    }

    #[test]
    fn report_scores_agreement_uses_the_newest_row_of_a_cell_and_skips_calibration_rows() {
        let mut calibration = l0("efficiency", Scope::Cell, "c1", true, "2026-12-12T08:00:00Z");
        calibration.calibration = true;
        let rows = vec![
            score(Layer::L1, "efficiency", Scope::Cell, "c1", "wasteful", false, "2026-12-12T01:00:00Z"),
            score(Layer::L1, "efficiency", Scope::Cell, "c1", "lean", true, "2026-12-12T02:00:00Z"),
            calibration,
        ];
        let report = report_of(&rows, &bad_map(&[("c1", false)]));
        let e = only(&report);
        assert_eq!(e.layer, Layer::L1);
        assert_eq!(e.total.runs, 2);
        assert_eq!(e.agreement.clone().unwrap(), Agreement { bad_scored: 0, bad_failing: 0, other_scored: 1, other_passing: 1 });
    }

    #[test]
    fn report_scores_prints_no_agreement_for_non_cell_scopes() {
        let rows = vec![l0("clean-close", Scope::Feature, "feat", true, "2026-12-12T00:00:00Z"), l0("no-guard-fight", Scope::Session, "s1", true, "2026-12-12T00:00:00Z")];
        let report = report_of(&rows, &BTreeMap::new());
        assert!(report.entries.iter().all(|e| e.agreement.is_none()));
        assert!(!render_text(&report).contains("agreement"));
        assert_eq!(render_json(&report)["scores"][0]["agreement"], Value::Null);
    }

    #[test]
    fn report_scores_with_no_rows_says_no_scores_recorded() {
        let report = report_of(&[], &BTreeMap::new());
        assert!(report.entries.is_empty());
        assert!(render_text(&report).contains(NO_SCORES));
        let doc = render_json(&report);
        assert_eq!(doc["recorded"], false);
        assert_eq!(doc["message"], NO_SCORES);
        assert_eq!(doc["scores"], json!([]));
    }

    fn put(root: &Path, relative: &str, body: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    #[test]
    fn report_scores_reads_known_bad_from_judge_revisions_and_rework_in_live_and_archived_cells() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        put(root, ".bee/cells/live-judged.json", r#"{"id":"live-judged","trace":{"semantic_judge":[{"verdict":"PASS"},{"verdict":"NEEDS_REVISION"}]}}"#);
        put(root, ".bee/cells/live-clean.json", r#"{"id":"live-clean","trace":{"semantic_judge":[{"verdict":"PASS"}]}}"#);
        put(root, ".bee/cells/archive/f/arch-rework.json", r#"{"id":"arch-rework","trace":{"reopened_for_rework":{"reason":"fix"}}}"#);
        put(root, ".bee/cells/archive/f/arch-flag-off.json", r#"{"id":"arch-flag-off","trace":{"reopened_for_rework":false}}"#);
        put(root, ".bee/cells/archive/f/arch-plain.json", r#"{"id":"arch-plain"}"#);
        let known = known_bad_cells(root);
        assert_eq!(known.get("live-judged"), Some(&true));
        assert_eq!(known.get("arch-rework"), Some(&true));
        assert_eq!(known.get("live-clean"), Some(&false));
        assert_eq!(known.get("arch-flag-off"), Some(&false));
        assert_eq!(known.get("arch-plain"), Some(&false));
    }

    #[test]
    fn report_scores_parses_its_flags_and_leaves_other_verbs_alone() {
        assert_eq!(parse(&args(&[])), Some(Opts { json: false, window: "7d".to_string() }));
        assert_eq!(parse(&args(&["--json", "--window", "48h"])), Some(Opts { json: true, window: "48h".to_string() }));
        assert_eq!(parse(&args(&["--window=14d"])), Some(Opts { json: false, window: "14d".to_string() }));
        assert_eq!(parse(&args(&["--window"])), None);
        assert_eq!(parse(&args(&["--bogus"])), None);
        assert!(try_native(&args(&["report", "errors"]), Instant::now()).is_none());
        assert!(try_native(&args(&["report", "scores", "--bogus"]), Instant::now()).is_none());
        assert_eq!(window_length("7d", now()), Some(Duration::days(7)));
        assert_eq!(window_length("nonsense", now()), None);
    }

    #[test]
    fn report_scores_is_in_the_registry_and_its_help_lists_its_flags() {
        let entry = crate::catalog::entries().iter().find(|e| e.name == "report.scores").expect("report.scores entry");
        assert_eq!(entry.invoke, "bee report scores");
        for flag in ["window", "json"] {
            assert!(entry.properties.contains_key(flag), "{flag}");
        }
        assert!(entry.required.is_empty());
    }

    #[test]
    fn report_scores_over_a_store_with_no_scores_file_says_no_scores_recorded() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        put(root, ".bee/cells/c1.json", r#"{"id":"c1"}"#);
        let report = build(&scores::read_rows(root), &known_bad_cells(root), week(), "7d", now());
        assert!(report.entries.is_empty());
        assert!(render_text(&report).contains(NO_SCORES));
        assert_eq!(render_json(&report)["recorded"], false);
    }

    fn bee_in(root: &Path, words: &[&str]) -> std::process::Output {
        std::process::Command::new(crate::test_support::built_bee())
            .args(words)
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_HERDING_JOB_ID")
            .current_dir(root)
            .output()
            .unwrap()
    }

    fn ledger(ts: &str, source: crate::errors::Source, code: &str, key: &str, value: &str) -> String {
        let event = crate::errors::ErrorEvent::new(ts, source, code, "pre-tool-use");
        let mut row = serde_json::to_value(&event).unwrap();
        row[key] = json!(value);
        format!("{row}\n")
    }

    fn onboarded_closed_feature() -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        put(&root, ".bee/onboarding.json", "{}\n");
        put(&root, ".bee/usage/feat-e2e.json", r#"{"closed_at":"2026-12-12T00:00:00Z"}"#);
        put(
            &root,
            ".bee/cells/archive/feat-e2e/e2e-1.json",
            &json!({"id": "e2e-1", "feature": "feat-e2e", "role": "code", "verify": "cargo test",
                "trace": {"verify_passed": true, "verify_command": "cargo test", "verify_output": "ok"}})
            .to_string(),
        );
        put(
            &root,
            ".bee/cells/archive/feat-e2e/e2e-2.json",
            &json!({"id": "e2e-2", "feature": "feat-e2e", "role": "test", "verify": "cargo test -- x",
                "trace": {"verify_passed": true, "verify_command": "cargo test", "verify_output": "ok"}})
            .to_string(),
        );
        put(
            &root,
            ".bee/mailbox/job-e1/job.json",
            &json!({"job_id": "job-e1", "feature": "feat-e2e", "role": "code", "cell_id": "e2e-1", "usage": {"total_tokens": 500}})
                .to_string(),
        );
        put(&root, ".bee/mailbox/job-e2/job.json", &json!({"job_id": "job-e2", "feature": "feat-e2e", "role": "test", "cell_id": "e2e-2"}).to_string());
        let mut lines = String::new();
        for i in 0..3 {
            lines.push_str(&ledger(&format!("2026-12-12T01:00:0{i}Z"), crate::errors::Source::CliRefusal, "bad_flag", "job", "job-e1"));
        }
        for i in 0..2 {
            lines.push_str(&ledger(&format!("2026-12-12T02:00:0{i}Z"), crate::errors::Source::GuardDeny, "no_secret", "session", "s-e2e"));
        }
        put(&root, ".bee/logs/errors.jsonl", &lines);
        (tmp, root)
    }

    const FIVE_CHECKS: [&str; 5] = ["clean-close", "no-flail", "proof-recorded", "no-guard-fight", "tokens-in-band"];

    #[test]
    fn report_scores_binary_eval_run_writes_l0_rows_once_and_the_report_lists_the_five_checks() {
        let (_tmp, root) = onboarded_closed_feature();
        let first = bee_in(&root, &["eval", "run", "--json"]);
        assert!(first.status.success(), "{}{}", String::from_utf8_lossy(&first.stdout), String::from_utf8_lossy(&first.stderr));
        let rows = scores::read_rows(&root);
        let pairs: std::collections::BTreeSet<(String, String)> = rows.iter().map(|r| (r.check.clone(), r.subject.clone())).collect();
        assert_eq!(pairs.len(), rows.len(), "{rows:?}");
        for pair in [
            ("clean-close", "feat-e2e"),
            ("no-flail", "e2e-1"),
            ("no-flail", "e2e-2"),
            ("proof-recorded", "e2e-1"),
            ("proof-recorded", "e2e-2"),
            ("tokens-in-band", "job-e1"),
            ("tokens-in-band", "job-e2"),
            ("no-guard-fight", "s-e2e"),
        ] {
            assert!(pairs.contains(&(pair.0.to_string(), pair.1.to_string())), "{pair:?} in {pairs:?}");
        }
        let label = |check: &str, subject: &str| rows.iter().find(|r| r.check == check && r.subject == subject).unwrap().label.clone();
        assert_eq!(label("no-flail", "e2e-1"), "fail");
        assert_eq!(label("no-flail", "e2e-2"), "pass");
        assert_eq!(label("proof-recorded", "e2e-1"), "pass");
        assert_eq!(label("proof-recorded", "e2e-2"), "fail");
        assert_eq!(label("no-guard-fight", "s-e2e"), "fail");
        assert_eq!(label("tokens-in-band", "job-e2"), scores::INSUFFICIENT);
        assert!(rows.iter().all(|r| r.layer == Layer::L0));
        let before = std::fs::read(scores::scores_path(&root)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let second = bee_in(&root, &["eval", "run", "--json"]);
        assert!(second.status.success(), "{}", String::from_utf8_lossy(&second.stdout));
        let doc: Value = serde_json::from_slice(&second.stdout).unwrap();
        assert_eq!(doc["scores"]["new_rows"], 0, "{doc}");
        assert_eq!(std::fs::read(scores::scores_path(&root)).unwrap(), before);
        let backfill = bee_in(&root, &["eval", "backfill", "--json"]);
        assert!(backfill.status.success(), "{}", String::from_utf8_lossy(&backfill.stdout));
        let doc: Value = serde_json::from_slice(&backfill.stdout).unwrap();
        assert_eq!(doc["features"], json!(["feat-e2e"]), "{doc}");
        assert_eq!(doc["scores"]["new_rows"], 0, "{doc}");
        assert_eq!(std::fs::read(scores::scores_path(&root)).unwrap(), before);
        let report = bee_in(&root, &["report", "scores", "--json"]);
        assert!(report.status.success());
        let doc: Value = serde_json::from_slice(&report.stdout).unwrap();
        assert_eq!(doc["schema"], SCHEMA);
        assert_eq!(doc["recorded"], true);
        let listed: Vec<&str> = doc["scores"].as_array().unwrap().iter().map(|e| e["check"].as_str().unwrap()).collect();
        for check in FIVE_CHECKS {
            assert!(listed.contains(&check), "{check} in {listed:?}");
        }
        let flail = doc["scores"].as_array().unwrap().iter().find(|e| e["check"] == "no-flail").unwrap();
        assert_eq!((flail["layer"].as_str(), flail["runs"].as_u64(), flail["failed"].as_u64()), (Some("L0"), Some(2), Some(1)), "{flail}");
        assert_eq!(flail["too_few_runs"], true);
        assert!(flail["agreement"].is_object(), "{flail}");
    }

    const REAL_STORE: &str = "/mnt/data/Projects/goglbe/beehive";

    fn store_fingerprint(root: &Path) -> Vec<(String, Option<Vec<u8>>)> {
        let mut paths = vec![scores::scores_path(root)];
        let mut stack = vec![scores::scorers_dir(root), root.join(".bee").join("eval")];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        let mut out: Vec<(String, Option<Vec<u8>>)> = paths.iter().map(|p| (p.display().to_string(), std::fs::read(p).ok())).collect();
        for kind in ["eval-upkeep", "eval-l1"] {
            out.push((kind.to_string(), Some(crate::audit::rows(root, Some(kind), None).len().to_string().into_bytes())));
        }
        out
    }

    #[test]
    fn report_scores_and_eval_backfill_dry_run_on_the_real_store_exit_zero_and_write_no_score_state() {
        let root = Path::new(REAL_STORE);
        if !root.join(".bee").join("onboarding.json").is_file() {
            eprintln!("skipped: no store at {REAL_STORE}");
            return;
        }
        let before = store_fingerprint(root);
        let backfill = bee_in(root, &["eval", "backfill", "--dry-run", "--json"]);
        assert!(backfill.status.success(), "{}{}", String::from_utf8_lossy(&backfill.stdout), String::from_utf8_lossy(&backfill.stderr));
        let doc: Value = serde_json::from_slice(&backfill.stdout).unwrap();
        assert_eq!(doc["schema"], "bee-eval-backfill/1");
        assert_eq!(doc["dry_run"], true);
        let report = bee_in(root, &["report", "scores", "--json"]);
        assert!(report.status.success(), "{}", String::from_utf8_lossy(&report.stderr));
        let doc: Value = serde_json::from_slice(&report.stdout).unwrap();
        assert_eq!(doc["schema"], SCHEMA);
        assert_eq!(store_fingerprint(root), before);
    }
}
