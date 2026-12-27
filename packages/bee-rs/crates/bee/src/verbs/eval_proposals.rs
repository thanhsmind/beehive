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
    let text = crate::fsutil::read_log_text(&root.join(".bee").join("logs").join("timings.jsonl")).unwrap_or_default();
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
