use crate::scores::{Layer, Scope, ScoreRow, Scorer, SCHEMA};
use crate::verbs::report_errors::Row;
use crate::verbs::report_outcomes::{find_cell_files, l0_facts};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Stamp = DateTime<Utc>;

pub(crate) const FLAIL_MIN_ROWS: usize = 3;
pub(crate) const GUARD_FIGHT_MIN_ROWS: usize = 2;
const GUARD_DENY: &str = "guard-deny";
const SAMPLE_HEX: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    Pass,
    Fail,
    Insufficient,
}

impl Verdict {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "pass",
            Verdict::Fail => "fail",
            Verdict::Insufficient => crate::scores::INSUFFICIENT,
        }
    }
}

pub(crate) type Scored = (Verdict, String);

#[derive(Debug, Clone, Default)]
pub(crate) struct Cell {
    pub id: String,
    pub feature: String,
    pub role: String,
    pub verify: Option<String>,
    pub fix_first: bool,
    pub verify_passed: Option<bool>,
    pub verify_command: Option<String>,
    pub verify_output: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Job {
    pub id: String,
    pub feature: String,
    pub role: Option<String>,
    pub cell: Option<String>,
    pub stalled: bool,
    pub tokens: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Facts {
    pub cells: Vec<Cell>,
    pub jobs: Vec<Job>,
    pub reopens: BTreeMap<String, usize>,
    pub rejections: BTreeMap<String, usize>,
    pub lines: BTreeMap<String, u64>,
}

pub(crate) struct Window {
    pub since: Option<Stamp>,
    pub until: Stamp,
}

pub(crate) fn no_flail(cell: &str, rows: &[Row], jobs: &[Job]) -> Scored {
    if !jobs.iter().any(|j| j.cell.as_deref() == Some(cell)) {
        return (Verdict::Insufficient, "no herded job is tied to the cell".to_string());
    }
    let mut by_print: BTreeMap<&str, usize> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.cell.as_deref() == Some(cell)) {
        *by_print.entry(row.fingerprint.as_str()).or_default() += 1;
    }
    match by_print.iter().max_by_key(|(_, n)| **n) {
        Some((print, n)) if *n >= FLAIL_MIN_ROWS => {
            (Verdict::Fail, format!("fingerprint {print} has {n} ledger rows tied to the cell"))
        }
        Some((_, n)) => (Verdict::Pass, format!("the most repeated fingerprint has {n} ledger row(s)")),
        None => (Verdict::Pass, "no ledger row is tied to the cell".to_string()),
    }
}

pub(crate) fn clean_close(feature: &str, reopens: usize, rejections: usize, cells: &[Cell], jobs: &[Job]) -> Scored {
    let fix_first = cells.iter().filter(|c| c.feature == feature && c.fix_first).count();
    let stalled = jobs.iter().filter(|j| j.feature == feature && j.stalled).count();
    let reworked = reopens.saturating_sub(rejections);
    let mut detail = format!("{reworked} gate reopen(s), {fix_first} fix-first cell(s), {stalled} stalled job(s)");
    if rejections > 0 {
        detail.push_str(&format!(", {rejections} owner rejection(s) not counted"));
    }
    if reworked + fix_first + stalled == 0 {
        (Verdict::Pass, detail)
    } else {
        (Verdict::Fail, detail)
    }
}

pub(crate) fn proof_recorded(cell: &Cell) -> Option<Scored> {
    if !matches!(cell.role.as_str(), "code" | "test") {
        return None;
    }
    let mut missing = Vec::new();
    if cell.verify_passed != Some(true) {
        missing.push("verify_passed is not true");
    }
    if cell.verify_command.is_none() || cell.verify_command != cell.verify {
        missing.push("verify_command does not equal the cell verify");
    }
    if cell.verify_output.as_deref().is_none_or(|o| o.trim().is_empty()) {
        missing.push("verify_output is empty");
    }
    Some(if missing.is_empty() {
        (Verdict::Pass, "the trace records a passing run of the cell verify command".to_string())
    } else {
        (Verdict::Fail, missing.join("; "))
    })
}

pub(crate) fn no_guard_fight(session: &str, rows: &[Row]) -> Scored {
    let mut by_code: BTreeMap<&str, usize> = BTreeMap::new();
    for row in rows.iter().filter(|r| r.session.as_deref() == Some(session) && r.source == GUARD_DENY) {
        *by_code.entry(row.code.as_str()).or_default() += 1;
    }
    match by_code.iter().max_by_key(|(_, n)| **n) {
        Some((code, n)) if *n >= GUARD_FIGHT_MIN_ROWS => {
            (Verdict::Fail, format!("the session was denied {n} times with code {code}"))
        }
        _ => (Verdict::Pass, "no guard-deny code repeats in the session".to_string()),
    }
}

pub(crate) fn tokens_in_band(job: &Job, lines: &BTreeMap<String, u64>) -> Scored {
    let Some(tokens) = job.tokens else {
        return (Verdict::Insufficient, "the job has no usage".to_string());
    };
    let Some(line) = job.role.as_ref().and_then(|r| lines.get(r)) else {
        return (Verdict::Insufficient, "the role has too few jobs with usage for an outlier line".to_string());
    };
    let detail = format!("{tokens} tokens against a line of {line}");
    if tokens <= *line {
        (Verdict::Pass, detail)
    } else {
        (Verdict::Fail, detail)
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string)
}

fn read_cell(value: &Value) -> Option<Cell> {
    let trace = value.get("trace");
    let in_trace = |key: &str| trace.and_then(|t| t.get(key));
    Some(Cell {
        id: text(value, "id")?,
        feature: text(value, "feature").unwrap_or_default(),
        role: text(value, "role").unwrap_or_default(),
        verify: text(value, "verify"),
        fix_first: in_trace("fix_first").is_some_and(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()) || v.as_bool() == Some(true)),
        verify_passed: in_trace("verify_passed").and_then(Value::as_bool),
        verify_command: in_trace("verify_command").and_then(Value::as_str).map(str::to_string),
        verify_output: in_trace("verify_output").and_then(Value::as_str).map(str::to_string),
    })
}

fn read_job(dir_name: &str, value: &Value) -> Job {
    Job {
        id: text(value, "job_id").unwrap_or_else(|| dir_name.to_string()),
        feature: text(value, "feature").unwrap_or_default(),
        role: text(value, "role"),
        cell: text(value, "cell_id"),
        stalled: text(value, "stall_reason").is_some(),
        tokens: value.get("usage").and_then(|u| u.get("total_tokens")).and_then(Value::as_u64).filter(|t| *t > 0),
    }
}

pub(crate) fn read_facts(root: &Path) -> Facts {
    let parse = |path: &Path| serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap_or_default()).ok();
    let cells = find_cell_files(root).iter().filter_map(|p| parse(p)).filter_map(|v| read_cell(&v)).collect();
    let mut jobs = Vec::new();
    for entry in std::fs::read_dir(root.join(".bee").join("mailbox")).into_iter().flatten().flatten() {
        if let Some(value) = parse(&entry.path().join("job.json")) {
            jobs.push(read_job(&entry.file_name().to_string_lossy(), &value));
        }
    }
    let facts = l0_facts(root);
    Facts { cells, jobs, reopens: facts.reopens, rejections: facts.rejections, lines: facts.lines }
}

fn l0_row(check: &str, scope: Scope, subject: &str, feature: Option<&str>, scored: Scored, run: &str, ts: &str) -> ScoreRow {
    let (verdict, reason) = scored;
    let pass = verdict == Verdict::Pass;
    ScoreRow {
        schema: SCHEMA.to_string(),
        ts: ts.to_string(),
        layer: Layer::L0,
        check: check.to_string(),
        scope,
        subject: subject.to_string(),
        feature: feature.filter(|f| !f.is_empty()).map(str::to_string),
        label: verdict.label().to_string(),
        score: if pass { 1.0 } else { 0.0 },
        passed: pass,
        reason,
        rubric_sha: None,
        model: None,
        run: run.to_string(),
        calibration: false,
    }
}

pub(crate) fn candidates(facts: &Facts, rows: &[Row], features: &[String], window: &Window, run: &str, ts: &str) -> Vec<ScoreRow> {
    let wanted: BTreeSet<&str> = features.iter().map(String::as_str).collect();
    let mut out = Vec::new();
    for feature in &wanted {
        let reopens = facts.reopens.get(*feature).copied().unwrap_or(0);
        let rejections = facts.rejections.get(*feature).copied().unwrap_or(0);
        let scored = clean_close(feature, reopens, rejections, &facts.cells, &facts.jobs);
        out.push(l0_row("clean-close", Scope::Feature, feature, Some(feature), scored, run, ts));
    }
    for cell in facts.cells.iter().filter(|c| wanted.contains(c.feature.as_str())) {
        let scored = no_flail(&cell.id, rows, &facts.jobs);
        out.push(l0_row("no-flail", Scope::Cell, &cell.id, Some(&cell.feature), scored, run, ts));
        if let Some(scored) = proof_recorded(cell) {
            out.push(l0_row("proof-recorded", Scope::Cell, &cell.id, Some(&cell.feature), scored, run, ts));
        }
    }
    for job in facts.jobs.iter().filter(|j| wanted.contains(j.feature.as_str())) {
        let scored = tokens_in_band(job, &facts.lines);
        out.push(l0_row("tokens-in-band", Scope::Job, &job.id, Some(&job.feature), scored, run, ts));
    }
    let in_window = |r: &&Row| window.since.is_none_or(|s| r.at > s) && r.at <= window.until;
    let sessions: BTreeSet<&str> = rows.iter().filter(in_window).filter_map(|r| r.session.as_deref()).collect();
    for session in sessions {
        let scored = no_guard_fight(session, rows);
        out.push(l0_row("no-guard-fight", Scope::Session, session, None, scored, run, ts));
    }
    out
}

pub(crate) fn fresh(existing: &[ScoreRow], candidates: Vec<ScoreRow>) -> Vec<ScoreRow> {
    let mut seen: BTreeSet<(String, String)> =
        existing.iter().filter(|r| r.layer == Layer::L0).map(|r| (r.check.clone(), r.subject.clone())).collect();
    candidates.into_iter().filter(|r| seen.insert((r.check.clone(), r.subject.clone()))).collect()
}

pub(crate) fn summary(rows: &[ScoreRow], run: &str) -> Value {
    let mut checks: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for row in rows {
        *checks.entry(row.check.as_str()).or_default().entry(row.label.as_str()).or_default() += 1;
    }
    let by_check: BTreeMap<&str, Value> = checks
        .into_iter()
        .map(|(check, counts)| {
            let count = |label: &str| counts.get(label).copied().unwrap_or(0);
            let entry = json!({
                "pass": count("pass"),
                "fail": count("fail"),
                "insufficient": count(crate::scores::INSUFFICIENT),
            });
            (check, entry)
        })
        .collect();
    json!({"run": run, "new_rows": rows.len(), "checks": by_check})
}

pub(crate) fn in_sample(cell: &str, scorer: &str, rate: f64) -> bool {
    let hex = crate::devtools::sha256_hex(format!("{cell}\n{scorer}").as_bytes());
    let Ok(head) = u64::from_str_radix(&hex[..SAMPLE_HEX], 16) else { return false };
    (head as f64 / (1u64 << (SAMPLE_HEX * 4)) as f64) < rate
}

pub(crate) fn l1_sample(cells: &[Cell], features: &[String], scorer: &Scorer) -> Vec<Value> {
    let wanted: BTreeSet<&str> = features.iter().map(String::as_str).collect();
    let mut picked: Vec<&Cell> = cells
        .iter()
        .filter(|c| wanted.contains(c.feature.as_str()) && scorer.scope.contains(&c.role))
        .filter(|c| in_sample(&c.id, &scorer.id, scorer.sampling_rate))
        .collect();
    picked.sort_by(|a, b| a.id.cmp(&b.id));
    picked.dedup_by(|a, b| a.id == b.id);
    picked.iter().map(|c| json!({"cell": c.id, "feature": c.feature, "role": c.role})).collect()
}
