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
