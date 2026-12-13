use crate::jsjson;
use crate::roots::{resolve_store_root_worktree, RootsWt, StoreRoots};
use crate::scores::{self, ScoreRow};
use crate::verbs::report_errors::{error_rows, Row};
use crate::verbs::{emit_no_root_error, emit_unsupported_root, record_timing};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const SCHEMA: &str = "bee-proposal/1";
const LIST_SCHEMA: &str = "bee-eval-proposals/1";
const ADD_CMD: &str = "eval proposal add";
const MERGED_CMD: &str = "eval proposal merged";
const LIST_CMD: &str = "eval proposal list";
const CHECK_PREFIX: &str = "check:";
const BASELINE_DAYS: i64 = 7;
const PER_THOUSAND: f64 = 1000.0;

type Stamp = DateTime<Utc>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Verdict {
    Moved,
    NotMoved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Body {
    Draft {
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        change: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pbi: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        branch: Option<String>,
    },
    NoChange {
        reason: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
    },
    Merged {
        commit: String,
        baseline: f64,
    },
    Verdict {
        verdict: Verdict,
        baseline: f64,
        after: f64,
        runs: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ProposalEvent {
    pub schema: String,
    pub ts: String,
    pub key: String,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ProposalState {
    Drafted,
    Retired { at: Stamp },
    Merged { at: Stamp, baseline: f64 },
    Moved,
    NotMoved,
}

impl ProposalState {
    pub(crate) fn word(&self) -> &'static str {
        match self {
            ProposalState::Drafted => "drafted",
            ProposalState::Retired { .. } => "retired",
            ProposalState::Merged { .. } => "merged",
            ProposalState::Moved => "moved",
            ProposalState::NotMoved => "not_moved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rate {
    pub events: usize,
    pub exposure: usize,
    pub value: f64,
}

pub(crate) fn proposals_path(root: &Path) -> PathBuf {
    root.join(".bee").join("eval").join("proposals.jsonl")
}

fn stamp_text(at: Stamp) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn parse_stamp(text: &str) -> Option<Stamp> {
    DateTime::parse_from_rfc3339(text.trim()).ok().map(|d| d.with_timezone(&Utc))
}

pub(crate) fn read_events(root: &Path) -> Vec<ProposalEvent> {
    let text = std::fs::read_to_string(proposals_path(root)).unwrap_or_default();
    text.lines().filter_map(|line| serde_json::from_str::<ProposalEvent>(line).ok()).collect()
}

pub(crate) fn append(root: &Path, event: &ProposalEvent) -> Result<(), String> {
    let value = serde_json::to_value(event).map_err(|e| format!("cannot encode the proposal event: {e}"))?;
    let path = proposals_path(root);
    crate::fsutil::append_jsonl(&path, &value).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub(crate) fn fold(events: &[ProposalEvent]) -> BTreeMap<String, ProposalState> {
    let mut states = BTreeMap::new();
    for event in events {
        let Some(at) = parse_stamp(&event.ts) else { continue };
        let state = match &event.body {
            Body::Draft { .. } => ProposalState::Drafted,
            Body::NoChange { .. } => ProposalState::Retired { at },
            Body::Merged { baseline, .. } => ProposalState::Merged { at, baseline: *baseline },
            Body::Verdict { verdict: Verdict::Moved, .. } => ProposalState::Moved,
            Body::Verdict { verdict: Verdict::NotMoved, .. } => ProposalState::NotMoved,
        };
        states.insert(event.key.clone(), state);
    }
    states
}

fn timing_rows(root: &Path, from: Stamp, to: Stamp) -> usize {
    let text = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap_or_default();
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|row| row.get("ts").and_then(Value::as_str).and_then(parse_stamp))
        .filter(|at| *at >= from && *at < to)
        .count()
}

fn check_rate(root: &Path, check: &str, from: Stamp, to: Stamp) -> Rate {
    let rows: Vec<_> = scores::read_rows(root)
        .into_iter()
        .filter(|row| row.check == check && row.label != scores::INSUFFICIENT && !row.calibration)
        .filter(|row| parse_stamp(&row.ts).is_some_and(|at| at >= from && at < to))
        .collect();
    let events = rows.iter().filter(|row| !row.passed).count();
    let exposure = rows.len();
    let value = if exposure == 0 { 0.0 } else { events as f64 / exposure as f64 };
    Rate { events, exposure, value }
}

fn fingerprint_rate(root: &Path, fingerprint: &str, from: Stamp, to: Stamp) -> Rate {
    let events = error_rows(root).iter().filter(|row| row.fingerprint == fingerprint && row.at >= from && row.at < to).count();
    let exposure = timing_rows(root, from, to);
    let value = if exposure == 0 { 0.0 } else { events as f64 * PER_THOUSAND / exposure as f64 };
    Rate { events, exposure, value }
}

pub(crate) fn rate(root: &Path, key: &str, from: Stamp, to: Stamp) -> Rate {
    match key.strip_prefix(CHECK_PREFIX) {
        Some(check) => check_rate(root, check, from, to),
        None => fingerprint_rate(root, key, from, to),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Why {
    Threshold { count: usize },
    NotMoved { baseline: f64, after: f64, runs: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Due {
    pub key: String,
    pub why: Why,
}

impl Due {
    pub(crate) fn json(&self) -> Value {
        match &self.why {
            Why::Threshold { count } => json!({"key": self.key, "reason": "threshold", "count": count}),
            Why::NotMoved { baseline, after, runs } => {
                json!({"key": self.key, "reason": "not_moved", "baseline": baseline, "after": after, "runs": runs})
            }
        }
    }
}

pub(crate) fn window_events(rows: &[Row], score_rows: &[ScoreRow], since: Option<Stamp>) -> BTreeMap<String, Vec<Stamp>> {
    let mut out: BTreeMap<String, Vec<Stamp>> = BTreeMap::new();
    for row in rows.iter().filter(|r| since.is_none_or(|s| r.at > s)) {
        out.entry(row.fingerprint.clone()).or_default().push(row.at);
    }
    for row in score_rows.iter().filter(|r| !r.passed && r.label != scores::INSUFFICIENT && !r.calibration) {
        let Some(at) = parse_stamp(&row.ts).filter(|at| since.is_none_or(|s| *at > s)) else { continue };
        out.entry(format!("{CHECK_PREFIX}{}", row.check)).or_default().push(at);
    }
    out
}

pub(crate) fn recurred_count(state: Option<&ProposalState>, times: &[Stamp]) -> usize {
    match state {
        Some(ProposalState::Retired { at }) => times.iter().filter(|t| *t > at).count(),
        _ => times.len(),
    }
}

pub(crate) fn is_quiet_retired(state: Option<&ProposalState>, times: &[Stamp], min: usize) -> bool {
    matches!(state, Some(ProposalState::Retired { .. })) && recurred_count(state, times) < min
}

fn last_verdict(events: &[ProposalEvent], key: &str) -> Option<(f64, f64, usize)> {
    events.iter().rev().filter(|e| e.key == key).find_map(|e| match &e.body {
        Body::Verdict { baseline, after, runs, .. } => Some((*baseline, *after, *runs)),
        _ => None,
    })
}

pub(crate) fn due_keys(events: &[ProposalEvent], windowed: &BTreeMap<String, Vec<Stamp>>, min: usize) -> Vec<Due> {
    let states = fold(events);
    let mut due: Vec<Due> = windowed
        .iter()
        .filter(|(key, _)| !matches!(states.get(*key), Some(ProposalState::NotMoved)))
        .filter_map(|(key, times)| {
            let state = states.get(key);
            let open = matches!(state, None | Some(ProposalState::Retired { .. }));
            let count = recurred_count(state, times);
            (open && count >= min).then(|| Due { key: key.clone(), why: Why::Threshold { count } })
        })
        .collect();
    for (key, state) in &states {
        if *state == ProposalState::NotMoved {
            let (baseline, after, runs) = last_verdict(events, key).unwrap_or((0.0, 0.0, 0));
            due.push(Due { key: key.clone(), why: Why::NotMoved { baseline, after, runs } });
        }
    }
    due
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Check {
    pub key: String,
    pub baseline: f64,
    pub after: f64,
    pub runs: usize,
    pub verdict: Option<Verdict>,
}

impl Check {
    pub(crate) fn word(&self) -> &'static str {
        match self.verdict {
            Some(Verdict::Moved) => "moved",
            Some(Verdict::NotMoved) => "not_moved",
            None => "too_few_runs",
        }
    }

    pub(crate) fn event(&self, now: Stamp) -> Option<ProposalEvent> {
        let verdict = self.verdict?;
        Some(event(&self.key, now, Body::Verdict { verdict, baseline: self.baseline, after: self.after, runs: self.runs }))
    }
}

pub(crate) fn merged_checks(root: &Path, events: &[ProposalEvent], min_runs: usize, min_scored: usize, moved_ratio: f64, now: Stamp) -> Vec<Check> {
    fold(events)
        .into_iter()
        .filter_map(|(key, state)| {
            let ProposalState::Merged { at, baseline } = state else { return None };
            let runs = timing_rows(root, at, now);
            let measured = rate(root, &key, at, now);
            let after = measured.value;
            let scored_ok = !key.starts_with(CHECK_PREFIX) || measured.exposure >= min_scored;
            let verdict = (runs >= min_runs && scored_ok).then_some(if after <= moved_ratio * baseline { Verdict::Moved } else { Verdict::NotMoved });
            Some(Check { key, baseline, after, runs, verdict })
        })
        .collect()
}

fn commit_time(root: &Path, commit: &str) -> Option<Stamp> {
    if commit.is_empty() || commit.starts_with('-') {
        return None;
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["show", "-s", "--format=%cI"])
        .arg(format!("{commit}^{{commit}}"))
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_stamp(String::from_utf8_lossy(&out.stdout).trim())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Draft,
    NoChange,
}

#[derive(Debug)]
struct AddInput {
    key: String,
    outcome: Outcome,
    reason: String,
    change: Option<String>,
    evidence: Vec<String>,
    pbi: Option<String>,
    branch: Option<String>,
}

fn event(key: &str, now: Stamp, body: Body) -> ProposalEvent {
    ProposalEvent { schema: SCHEMA.to_string(), ts: stamp_text(now), key: key.to_string(), body }
}

fn add(root: &Path, input: &AddInput, now: Stamp) -> Result<ProposalEvent, String> {
    if input.key.trim().is_empty() {
        return Err("--key must name a fingerprint or a check:<id> key".to_string());
    }
    if input.reason.trim().is_empty() {
        return Err("--reason must say why: the problem for a draft, the cause for no_change".to_string());
    }
    let key = input.key.trim();
    match fold(&read_events(root)).get(key) {
        Some(ProposalState::Drafted) => return Err(format!("{key} has an open draft; record merged for it before another proposal")),
        Some(ProposalState::Merged { .. }) => return Err(format!("{key} is merged and has no verdict yet")),
        _ => {}
    }
    let body = match input.outcome {
        Outcome::Draft => Body::Draft {
            reason: input.reason.trim().to_string(),
            change: input.change.clone(),
            evidence: input.evidence.clone(),
            pbi: input.pbi.clone(),
            branch: input.branch.clone(),
        },
        Outcome::NoChange => {
            if input.change.is_some() || input.pbi.is_some() || input.branch.is_some() {
                return Err("--change, --pbi and --branch go with --outcome draft".to_string());
            }
            Body::NoChange { reason: input.reason.trim().to_string(), evidence: input.evidence.clone() }
        }
    };
    let written = event(key, now, body);
    append(root, &written)?;
    Ok(written)
}

fn merge(root: &Path, key: &str, commit: &str, committed_at: Stamp, now: Stamp) -> Result<ProposalEvent, String> {
    let key = key.trim();
    match fold(&read_events(root)).get(key) {
        Some(ProposalState::Drafted) => {}
        Some(other) => return Err(format!("{key} is {}, not an open draft; add a draft first", other.word())),
        None => return Err(format!("{key} has no draft; add one first")),
    }
    let baseline = rate(root, key, committed_at - Duration::days(BASELINE_DAYS), committed_at).value;
    let written = event(key, now, Body::Merged { commit: commit.to_string(), baseline });
    append(root, &written)?;
    Ok(written)
}

fn list_json(states: &BTreeMap<String, ProposalState>) -> Value {
    let proposals: Vec<Value> = states
        .iter()
        .map(|(key, state)| {
            let mut item = Map::new();
            item.insert("key".into(), json!(key));
            item.insert("state".into(), json!(state.word()));
            match state {
                ProposalState::Retired { at } => {
                    item.insert("at".into(), json!(stamp_text(*at)));
                }
                ProposalState::Merged { at, baseline } => {
                    item.insert("at".into(), json!(stamp_text(*at)));
                    item.insert("baseline".into(), json!(baseline));
                }
                _ => {}
            }
            Value::Object(item)
        })
        .collect();
    json!({"schema": LIST_SCHEMA, "proposals": proposals})
}

fn list_text(states: &BTreeMap<String, ProposalState>) -> String {
    if states.is_empty() {
        return "no proposals recorded".to_string();
    }
    states.iter().map(|(key, state)| format!("{key}  {}", state.word())).collect::<Vec<_>>().join("\n")
}

struct Flags {
    json: bool,
    values: BTreeMap<String, String>,
}

impl Flags {
    fn text(&self, name: &str) -> Option<String> {
        self.values.get(name).cloned()
    }
}

fn parse_flags(tokens: &[OsString], valued: &[&str]) -> Option<Flags> {
    let mut flags = Flags { json: false, values: BTreeMap::new() };
    let mut iter = tokens.iter();
    while let Some(token) = iter.next() {
        let text = token.to_str()?;
        if text == "--json" {
            flags.json = true;
            continue;
        }
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (text, None),
        };
        let name = name.strip_prefix("--")?;
        if !valued.contains(&name) {
            return None;
        }
        let value = match inline {
            Some(v) => v,
            None => iter.next()?.to_str()?.to_string(),
        };
        flags.values.insert(name.to_string(), value);
    }
    Some(flags)
}

fn split_ids(text: Option<String>) -> Vec<String> {
    text.unwrap_or_default().split(',').map(str::trim).filter(|id| !id.is_empty()).map(str::to_string).collect()
}

fn add_input(flags: &Flags) -> Result<AddInput, String> {
    let outcome = match flags.text("outcome").as_deref() {
        Some("draft") => Outcome::Draft,
        Some("no_change") => Outcome::NoChange,
        _ => return Err("--outcome must be draft or no_change".to_string()),
    };
    Ok(AddInput {
        key: flags.text("key").ok_or("--key is required")?,
        outcome,
        reason: flags.text("reason").unwrap_or_default(),
        change: flags.text("change"),
        evidence: split_ids(flags.text("evidence")),
        pbi: flags.text("pbi"),
        branch: flags.text("branch"),
    })
}

fn add_text(written: &ProposalEvent) -> String {
    match &written.body {
        Body::NoChange { .. } => format!("proposal {}: no_change recorded", written.key),
        _ => format!("proposal {}: draft recorded", written.key),
    }
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "eval" || args.get(1)?.to_str()? != "proposal" {
        return None;
    }
    let rest = args.get(3..)?;
    match args.get(2)?.to_str()? {
        "add" => Some(run_add(&parse_flags(rest, &["key", "outcome", "reason", "change", "evidence", "pbi", "branch"])?, t0)),
        "merged" => Some(run_merged(&parse_flags(rest, &["key", "commit"])?, t0)),
        "list" => Some(run_list(&parse_flags(rest, &[])?, t0)),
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

fn finish(cmd: &str, json: bool, roots: &StoreRoots, t0: Instant, doc: Value, text: String) -> ExitCode {
    if json {
        println!("{}", jsjson::stringify_pretty(&doc));
    } else {
        println!("{text}");
    }
    record_timing(&roots.root, cmd, t0, true);
    ExitCode::SUCCESS
}

fn run_add(flags: &Flags, t0: Instant) -> ExitCode {
    let input = match add_input(flags) {
        Ok(input) => input,
        Err(why) => return fail(ADD_CMD, flags.json, &why),
    };
    let roots = match store(ADD_CMD, flags.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    match add(&roots.main_root(), &input, Utc::now()) {
        Ok(written) => {
            let doc = serde_json::to_value(&written).unwrap_or(Value::Null);
            finish(ADD_CMD, flags.json, &roots, t0, doc, add_text(&written))
        }
        Err(why) => fail(ADD_CMD, flags.json, &why),
    }
}

fn run_merged(flags: &Flags, t0: Instant) -> ExitCode {
    let (Some(key), Some(commit)) = (flags.text("key"), flags.text("commit")) else {
        return fail(MERGED_CMD, flags.json, "--key and --commit are required");
    };
    let roots = match store(MERGED_CMD, flags.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let root = roots.main_root();
    let Some(committed_at) = commit_time(&root, &commit) else {
        return fail(MERGED_CMD, flags.json, &format!("{commit} is not a commit in this repository"));
    };
    match merge(&root, &key, &commit, committed_at, Utc::now()) {
        Ok(written) => {
            let baseline = match &written.body {
                Body::Merged { baseline, .. } => *baseline,
                _ => 0.0,
            };
            let doc = serde_json::to_value(&written).unwrap_or(Value::Null);
            let text = format!("proposal {}: merged at {commit}, baseline {baseline:.3}", written.key);
            finish(MERGED_CMD, flags.json, &roots, t0, doc, text)
        }
        Err(why) => fail(MERGED_CMD, flags.json, &why),
    }
}

fn run_list(flags: &Flags, t0: Instant) -> ExitCode {
    let roots = match store(LIST_CMD, flags.json, t0) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let states = fold(&read_events(&roots.main_root()));
    finish(LIST_CMD, flags.json, &roots, t0, list_json(&states), list_text(&states))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::{ErrorEvent, Source};

    const T: &str = "2026-12-10T00:00:00Z";

    fn at(ts: &str) -> Stamp {
        parse_stamp(ts).unwrap()
    }

    fn repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee").join("logs")).unwrap();
        tmp
    }

    fn draft(key: &str) -> AddInput {
        AddInput {
            key: key.to_string(),
            outcome: Outcome::Draft,
            reason: "the verb refuses a valid flag".to_string(),
            change: Some("accept the flag".to_string()),
            evidence: vec!["20261213T054550Z".to_string()],
            pbi: None,
            branch: None,
        }
    }

    fn no_change(key: &str) -> AddInput {
        AddInput { outcome: Outcome::NoChange, change: None, evidence: Vec::new(), ..draft(key) }
    }

    fn store_text(root: &Path) -> String {
        std::fs::read_to_string(proposals_path(root)).unwrap_or_default()
    }

    fn state(root: &Path, key: &str) -> Option<ProposalState> {
        fold(&read_events(root)).get(key).copied()
    }

    fn write_timings(root: &Path, stamps: &[&str]) {
        let lines: String = stamps.iter().map(|ts| format!("{{\"ts\":\"{ts}\",\"cmd\":\"status\",\"ms\":1,\"ok\":true}}\n")).collect();
        std::fs::write(root.join(".bee").join("logs").join("timings.jsonl"), lines).unwrap();
    }

    fn write_errors(root: &Path, code: &str, stamps: &[&str]) -> String {
        let fingerprint = ErrorEvent::new(stamps[0], Source::CliRefusal, code, "cells add").fingerprint;
        let lines: String = stamps
            .iter()
            .map(|ts| {
                format!("{{\"schema\":\"bee-error/1\",\"ts\":\"{ts}\",\"source\":\"cli-refusal\",\"code\":\"{code}\",\"surface\":\"cells add\",\"fingerprint\":\"{fingerprint}\"}}\n")
            })
            .collect();
        std::fs::write(root.join(".bee").join("logs").join("errors.jsonl"), lines).unwrap();
        fingerprint
    }

    fn write_scores(root: &Path, check: &str, rows: &[(&str, bool)]) {
        for (i, (ts, passed)) in rows.iter().enumerate() {
            let row = scores::ScoreRow {
                schema: scores::SCHEMA.to_string(),
                ts: ts.to_string(),
                layer: scores::Layer::L0,
                check: check.to_string(),
                scope: scores::Scope::Cell,
                subject: format!("cell-{i}"),
                feature: None,
                label: if *passed { "pass" } else { "fail" }.to_string(),
                score: if *passed { 1.0 } else { 0.0 },
                passed: *passed,
                reason: String::new(),
                rubric_sha: None,
                model: None,
                run: "r".to_string(),
                calibration: false,
            };
            scores::append(root, &row).unwrap();
        }
    }

    fn write_calibration_scores(root: &Path, check: &str, rows: &[(&str, bool)]) {
        for (i, (ts, passed)) in rows.iter().enumerate() {
            let row = scores::ScoreRow {
                schema: scores::SCHEMA.to_string(),
                ts: ts.to_string(),
                layer: scores::Layer::L0,
                check: check.to_string(),
                scope: scores::Scope::Cell,
                subject: format!("cal-{i}"),
                feature: None,
                label: if *passed { "pass" } else { "fail" }.to_string(),
                score: if *passed { 1.0 } else { 0.0 },
                passed: *passed,
                reason: String::new(),
                rubric_sha: None,
                model: None,
                run: "cal".to_string(),
                calibration: true,
            };
            scores::append(root, &row).unwrap();
        }
    }

    fn merged_check_fixture(root: &Path, key: &str, timing: usize, scored: usize) {
        let stamps: Vec<String> = (0..timing).map(|i| format!("2026-12-10T00:{:02}:{:02}Z", i / 60 % 60, i % 60)).collect();
        let refs: Vec<&str> = stamps.iter().map(String::as_str).collect();
        write_timings(root, &refs);
        let after: Vec<(&str, bool)> = (0..scored).map(|_| ("2026-12-10T00:00:00Z", true)).collect();
        write_scores(root, key.trim_start_matches("check:"), &after);
        let merged = event_at(key, "2026-12-09T00:00:00Z", Body::Merged { commit: "abc".into(), baseline: 0.5 });
        crate::fsutil::append_jsonl(&proposals_path(root), &serde_json::to_value(&merged).unwrap()).unwrap();
    }

    #[test]
    fn proposal_check_key_with_many_timing_rows_but_too_few_scored_rows_has_no_verdict() {
        let repo = repo();
        let root = repo.path();
        merged_check_fixture(root, "check:efficiency", 500, 19);
        let checks = merged_checks(root, &read_events(root), 500, 20, 0.5, at("2026-12-11T00:00:00Z"));
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].runs, 500);
        assert_eq!(checks[0].verdict, None);
        assert_eq!(checks[0].word(), "too_few_runs");
    }

    #[test]
    fn proposal_check_key_with_enough_timing_and_scored_rows_gets_a_verdict_by_the_ratio() {
        let first = repo();
        let root = first.path();
        merged_check_fixture(root, "check:efficiency", 500, 20);
        let checks = merged_checks(root, &read_events(root), 500, 20, 0.5, at("2026-12-11T00:00:00Z"));
        assert_eq!(checks[0].verdict, Some(Verdict::Moved));
        let other = repo();
        let root = other.path();
        merged_check_fixture(root, "check:efficiency", 500, 0);
        let mut failing = vec![("2026-12-10T00:00:00Z", false); 20];
        failing.push(("2026-12-10T00:00:00Z", true));
        write_scores(root, "efficiency", &failing);
        let checks = merged_checks(root, &read_events(root), 500, 20, 0.5, at("2026-12-11T00:00:00Z"));
        assert_eq!(checks[0].verdict, Some(Verdict::NotMoved));
    }

    #[test]
    fn proposal_scored_floor_does_not_gate_a_fingerprint_key() {
        let repo = repo();
        let root = repo.path();
        merged_check_fixture(root, "fp-1", 500, 0);
        let checks = merged_checks(root, &read_events(root), 500, 20, 0.5, at("2026-12-11T00:00:00Z"));
        assert_eq!(checks[0].verdict, Some(Verdict::Moved));
    }

    #[test]
    fn proposal_calibration_rows_add_nothing_to_window_events_or_check_rate() {
        let repo = repo();
        let root = repo.path();
        write_calibration_scores(root, "efficiency", &[("2026-12-10T00:00:00Z", false), ("2026-12-10T00:00:01Z", false)]);
        write_scores(root, "efficiency", &[("2026-12-10T00:00:02Z", false), ("2026-12-10T00:00:03Z", true)]);
        let windowed = window_events(&[], &scores::read_rows(root), None);
        assert_eq!(windowed["check:efficiency"].len(), 1);
        let measured = rate(root, "check:efficiency", at("2026-12-01T00:00:00Z"), at("2026-12-11T00:00:00Z"));
        assert_eq!(measured, Rate { events: 1, exposure: 2, value: 0.5 });
    }

    fn event_at(key: &str, ts: &str, body: Body) -> ProposalEvent {
        ProposalEvent { schema: SCHEMA.to_string(), ts: ts.to_string(), key: key.to_string(), body }
    }

    #[test]
    fn proposal_fold_gives_one_state_per_key_from_the_last_event() {
        let verdict = |v| Body::Verdict { verdict: v, baseline: 4.0, after: 1.0, runs: 600 };
        let events = vec![
            event_at("a", "2026-12-01T00:00:00Z", draft_body()),
            event_at("b", "2026-12-01T00:00:01Z", Body::NoChange { reason: "noise".into(), evidence: Vec::new() }),
            event_at("c", "2026-12-01T00:00:02Z", draft_body()),
            event_at("c", "2026-12-02T00:00:00Z", Body::Merged { commit: "abc".into(), baseline: 4.0 }),
            event_at("d", "2026-12-01T00:00:03Z", draft_body()),
            event_at("d", "2026-12-02T00:00:00Z", Body::Merged { commit: "abc".into(), baseline: 4.0 }),
            event_at("d", "2026-12-03T00:00:00Z", verdict(Verdict::Moved)),
            event_at("e", "2026-12-01T00:00:04Z", draft_body()),
            event_at("e", "2026-12-02T00:00:00Z", Body::Merged { commit: "abc".into(), baseline: 4.0 }),
            event_at("e", "2026-12-03T00:00:00Z", verdict(Verdict::NotMoved)),
            event_at("e", "2026-12-04T00:00:00Z", draft_body()),
        ];
        let states = fold(&events);
        assert_eq!(states.len(), 5);
        assert_eq!(states["a"], ProposalState::Drafted);
        assert_eq!(states["b"], ProposalState::Retired { at: at("2026-12-01T00:00:01Z") });
        assert_eq!(states["c"], ProposalState::Merged { at: at("2026-12-02T00:00:00Z"), baseline: 4.0 });
        assert_eq!(states["d"], ProposalState::Moved);
        assert_eq!(states["e"], ProposalState::Drafted);
    }

    fn draft_body() -> Body {
        Body::Draft { reason: "r".into(), change: None, evidence: Vec::new(), pbi: None, branch: None }
    }

    #[test]
    fn proposal_event_round_trips_through_its_json_line_with_a_kind_tag() {
        let written = event_at("k", T, Body::Verdict { verdict: Verdict::NotMoved, baseline: 2.5, after: 2.5, runs: 700 });
        let line = serde_json::to_string(&written).unwrap();
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["schema"], "bee-proposal/1");
        assert_eq!(value["kind"], "verdict");
        assert_eq!(value["verdict"], "not_moved");
        assert_eq!(serde_json::from_str::<ProposalEvent>(&line).unwrap(), written);
    }

    #[test]
    fn proposal_add_records_a_draft_and_a_no_change_event() {
        let repo = repo();
        let root = repo.path();
        let first = add(root, &draft("fp-1"), at(T)).unwrap();
        assert!(matches!(first.body, Body::Draft { .. }));
        add(root, &no_change("fp-2"), at(T)).unwrap();
        assert_eq!(state(root, "fp-1"), Some(ProposalState::Drafted));
        assert_eq!(state(root, "fp-2"), Some(ProposalState::Retired { at: at(T) }));
        let lines: Vec<Value> = store_text(root).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(lines[0]["kind"], "draft");
        assert_eq!(lines[0]["evidence"], json!(["20261213T054550Z"]));
        assert_eq!(lines[1]["kind"], "no_change");
    }

    #[test]
    fn proposal_add_refuses_an_empty_reason_and_writes_nothing() {
        let repo = repo();
        let root = repo.path();
        for reason in ["", "   "] {
            let input = AddInput { reason: reason.to_string(), ..draft("fp-1") };
            assert!(add(root, &input, at(T)).unwrap_err().contains("--reason"));
        }
        assert_eq!(store_text(root), "");
        assert!(!proposals_path(root).exists());
    }

    #[test]
    fn proposal_add_refuses_a_key_with_an_open_draft_and_writes_nothing() {
        let repo = repo();
        let root = repo.path();
        add(root, &draft("fp-1"), at(T)).unwrap();
        let before = store_text(root);
        assert!(add(root, &draft("fp-1"), at(T)).unwrap_err().contains("open draft"));
        assert!(add(root, &no_change("fp-1"), at(T)).unwrap_err().contains("open draft"));
        assert_eq!(store_text(root), before);
    }

    #[test]
    fn proposal_add_refuses_a_key_merged_without_a_verdict_and_writes_nothing() {
        let repo = repo();
        let root = repo.path();
        add(root, &draft("fp-1"), at(T)).unwrap();
        merge(root, "fp-1", "abc", at(T), at(T)).unwrap();
        let before = store_text(root);
        assert!(add(root, &draft("fp-1"), at(T)).unwrap_err().contains("no verdict"));
        assert_eq!(store_text(root), before);
    }

    #[test]
    fn proposal_add_accepts_a_key_again_after_a_retire_or_a_verdict() {
        let repo = repo();
        let root = repo.path();
        add(root, &no_change("fp-1"), at(T)).unwrap();
        add(root, &draft("fp-1"), at(T)).unwrap();
        merge(root, "fp-1", "abc", at(T), at(T)).unwrap();
        append(root, &event_at("fp-1", T, Body::Verdict { verdict: Verdict::NotMoved, baseline: 1.0, after: 1.0, runs: 500 })).unwrap();
        add(root, &draft("fp-1"), at(T)).unwrap();
        assert_eq!(state(root, "fp-1"), Some(ProposalState::Drafted));
    }

    #[test]
    fn proposal_add_refuses_draft_only_flags_on_a_no_change() {
        let repo = repo();
        let input = AddInput { branch: Some("b".to_string()), ..no_change("fp-1") };
        assert!(add(repo.path(), &input, at(T)).unwrap_err().contains("--outcome draft"));
        assert!(!proposals_path(repo.path()).exists());
    }

    #[test]
    fn proposal_merged_records_the_commit_and_the_fingerprint_baseline() {
        let repo = repo();
        let root = repo.path();
        let fingerprint = write_errors(root, "bad_flag", &["2026-12-04T00:00:00Z", "2026-12-05T00:00:00Z", "2026-12-09T00:00:00Z", "2026-11-01T00:00:00Z", "2026-12-11T00:00:00Z"]);
        write_timings(
            root,
            &["2026-12-03T00:00:00Z", "2026-12-04T00:00:00Z", "2026-12-05T00:00:00Z", "2026-12-06T00:00:00Z", "2026-12-07T00:00:00Z", "2026-12-08T00:00:00Z", "2026-12-09T00:00:00Z", "2026-12-09T12:00:00Z", "2026-12-02T00:00:00Z", "2026-12-10T00:00:00Z", "2026-12-12T00:00:00Z"],
        );
        add(root, &draft(&fingerprint), at(T)).unwrap();
        let written = merge(root, &fingerprint, "abc123", at(T), at("2026-12-13T00:00:00Z")).unwrap();
        assert_eq!(written.body, Body::Merged { commit: "abc123".to_string(), baseline: 3.0 * 1000.0 / 8.0 });
        assert_eq!(state(root, &fingerprint), Some(ProposalState::Merged { at: at("2026-12-13T00:00:00Z"), baseline: 375.0 }));
    }

    #[test]
    fn proposal_merged_baseline_for_a_check_key_is_failed_per_scored_row() {
        let repo = repo();
        let root = repo.path();
        write_scores(
            root,
            "no-flail",
            &[("2026-12-04T00:00:00Z", false), ("2026-12-05T00:00:00Z", true), ("2026-12-06T00:00:00Z", true), ("2026-12-07T00:00:00Z", true), ("2026-11-01T00:00:00Z", false)],
        );
        write_scores(root, "clean-close", &[("2026-12-05T00:00:00Z", false)]);
        add(root, &draft("check:no-flail"), at(T)).unwrap();
        let written = merge(root, "check:no-flail", "abc123", at(T), at(T)).unwrap();
        assert_eq!(written.body, Body::Merged { commit: "abc123".to_string(), baseline: 0.25 });
    }

    #[test]
    fn proposal_rate_is_zero_without_exposure() {
        let repo = repo();
        let measured = rate(repo.path(), "fp-1", at("2026-12-01T00:00:00Z"), at(T));
        assert_eq!(measured, Rate { events: 0, exposure: 0, value: 0.0 });
        assert_eq!(rate(repo.path(), "check:no-flail", at("2026-12-01T00:00:00Z"), at(T)).value, 0.0);
    }

    #[test]
    fn proposal_merged_refuses_a_key_with_no_draft_and_writes_nothing() {
        let repo = repo();
        let root = repo.path();
        assert!(merge(root, "fp-1", "abc", at(T), at(T)).unwrap_err().contains("no draft"));
        add(root, &no_change("fp-2"), at(T)).unwrap();
        let before = store_text(root);
        assert!(merge(root, "fp-2", "abc", at(T), at(T)).unwrap_err().contains("retired"));
        assert_eq!(store_text(root), before);
        assert!(!store_text(root).contains("merged"));
    }

    #[test]
    fn proposal_list_prints_each_key_with_its_state_in_text_and_json() {
        let repo = repo();
        let root = repo.path();
        add(root, &draft("fp-b"), at(T)).unwrap();
        add(root, &no_change("fp-a"), at(T)).unwrap();
        add(root, &draft("fp-c"), at(T)).unwrap();
        merge(root, "fp-c", "abc", at(T), at(T)).unwrap();
        let states = fold(&read_events(root));
        let text = list_text(&states);
        assert_eq!(text.lines().collect::<Vec<_>>(), vec!["fp-a  retired", "fp-b  drafted", "fp-c  merged"]);
        let doc = list_json(&states);
        assert_eq!(doc["schema"], "bee-eval-proposals/1");
        assert_eq!(doc["proposals"][0], json!({"key": "fp-a", "state": "retired", "at": "2026-12-10T00:00:00.000Z"}));
        assert_eq!(doc["proposals"][1], json!({"key": "fp-b", "state": "drafted"}));
        assert_eq!(doc["proposals"][2]["baseline"], 0.0);
        assert_eq!(list_text(&BTreeMap::new()), "no proposals recorded");
    }

    #[test]
    fn proposal_commit_time_reads_the_committer_date_and_refuses_a_bad_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .current_dir(dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(args)
                .env("GIT_COMMITTER_DATE", "2026-12-01T10:00:00+00:00")
                .env("GIT_AUTHOR_DATE", "2026-12-01T10:00:00+00:00")
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        assert_eq!(commit_time(dir, "HEAD"), Some(at("2026-12-01T10:00:00Z")));
        assert_eq!(commit_time(dir, "nonexistent-ref"), None);
        assert_eq!(commit_time(dir, "--help"), None);
        assert_eq!(commit_time(dir, ""), None);
    }

    fn words(text: &str) -> Vec<OsString> {
        text.split_whitespace().map(OsString::from).collect()
    }

    #[test]
    fn proposal_flags_parse_spaced_and_equals_forms_and_refuse_unknown_flags() {
        let flags = parse_flags(&words("--key fp-1 --outcome=draft --json"), &["key", "outcome"]).unwrap();
        assert!(flags.json);
        assert_eq!(flags.text("key").as_deref(), Some("fp-1"));
        assert_eq!(flags.text("outcome").as_deref(), Some("draft"));
        assert!(parse_flags(&words("--nope x"), &["key"]).is_none());
        assert!(parse_flags(&words("--key"), &["key"]).is_none());
        assert!(parse_flags(&words("stray"), &["key"]).is_none());
    }

    #[test]
    fn proposal_add_input_needs_a_key_and_a_known_outcome() {
        let flags = parse_flags(&words("--key k --outcome nope"), &["key", "outcome"]).unwrap();
        assert!(add_input(&flags).unwrap_err().contains("--outcome"));
        let flags = parse_flags(&words("--outcome draft --reason r"), &["key", "outcome", "reason"]).unwrap();
        assert!(add_input(&flags).unwrap_err().contains("--key"));
        let flags = parse_flags(&words("--key k --outcome draft --reason r --evidence a,b,,c"), &["key", "outcome", "reason", "evidence"]).unwrap();
        assert_eq!(add_input(&flags).unwrap().evidence, vec!["a", "b", "c"]);
    }

    #[test]
    fn proposal_try_native_leaves_other_eval_verbs_alone() {
        let t0 = Instant::now();
        assert!(try_native(&words("eval run"), t0).is_none());
        assert!(try_native(&words("eval proposal"), t0).is_none());
        assert!(try_native(&words("eval proposal retire"), t0).is_none());
        assert!(try_native(&words("eval proposal add --bogus x"), t0).is_none());
        assert!(try_native(&words("status"), t0).is_none());
    }

    #[test]
    fn proposal_verbs_are_in_the_registry_and_their_help_lists_their_flags() {
        let flags = |leading: &[&str]| -> Vec<String> {
            let (entry, rest) = crate::catalog::resolve(leading).unwrap_or_else(|| panic!("{leading:?} is not in the registry"));
            assert!(rest.is_empty(), "{leading:?}");
            let mut names: Vec<String> = entry.properties.keys().cloned().collect();
            names.sort();
            names
        };
        assert_eq!(flags(&["eval", "proposal", "add"]), ["branch", "change", "evidence", "json", "key", "outcome", "pbi", "reason"]);
        assert_eq!(flags(&["eval", "proposal", "merged"]), ["commit", "json", "key"]);
        assert_eq!(flags(&["eval", "proposal", "list"]), ["json"]);
        let (add_entry, _) = crate::catalog::resolve(&["eval", "proposal", "add"]).unwrap();
        assert_eq!(add_entry.invoke, "bee eval proposal add");
        let mut required = add_entry.required.clone();
        required.sort();
        assert_eq!(required, ["key", "outcome", "reason"]);
    }

    #[test]
    fn proposal_add_verb_with_the_built_binary_refuses_a_second_draft_for_one_key_and_writes_nothing() {
        let repo = repo();
        let root = dunce::canonicalize(repo.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        let add = || {
            std::process::Command::new(crate::test_support::built_bee())
                .args(["eval", "proposal", "add", "--key", "fp-1", "--outcome", "draft", "--reason", "the verb refuses a valid flag", "--json"])
                .env_remove("BEE_HERDING_WORKER")
                .current_dir(&root)
                .output()
                .unwrap()
        };
        let first = add();
        assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stdout));
        let before = std::fs::read(proposals_path(&root)).unwrap();
        assert_eq!(String::from_utf8_lossy(&before).lines().count(), 1);
        let second = add();
        assert!(!second.status.success());
        let out: Value = serde_json::from_slice(&second.stdout).unwrap();
        assert!(out["error"].as_str().unwrap().contains("open draft"), "{out}");
        assert_eq!(std::fs::read(proposals_path(&root)).unwrap(), before);
        assert_eq!(state(&root, "fp-1"), Some(ProposalState::Drafted));
    }
}
