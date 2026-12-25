use super::feedback::{emit_success, js_trim, now_iso, random_uuid_v4};
use super::supervisor::{
    control_root_path, normalise_point_key, one_line, read_interventions, read_observations,
    supervisor_dir, MAX_POINT_KEY_CHARS,
};
use crate::fsutil::{append_jsonl, read_json, warn_corrupt_jsonl_line, ReadJson};
use crate::herding::mailbox;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::verbs::worktree::run_git;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

fn events_path(control: &Path) -> PathBuf {
    supervisor_dir(control).join("events.jsonl")
}

pub(crate) const EVENT_SIGNALS: [&str; 4] =
    ["self-correction", "boundary-approach", "test-on-unstable-contract", "budget-80"];

pub(crate) const MAX_EXCERPT_CHARS: usize = 300;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct Event {
    pub(crate) id: String,
    pub(crate) ts: String,
    pub(crate) signal: String,
    pub(crate) job_id: String,
    pub(crate) cell_id: Option<String>,
    pub(crate) target_session: Option<String>,
    pub(crate) point_key: String,
    pub(crate) excerpt: String,
    pub(crate) source: String,
}

impl Event {
    #[allow(dead_code)]
    pub(crate) fn new(
        signal: &str,
        job_id: &str,
        cell_id: Option<&str>,
        target_session: Option<&str>,
        point_key: &str,
        excerpt: &str,
        source: &str,
    ) -> Self {
        Self {
            id: random_uuid_v4(),
            ts: now_iso(),
            signal: signal.to_string(),
            job_id: job_id.to_string(),
            cell_id: cell_id.map(str::to_string),
            target_session: target_session.map(str::to_string),
            point_key: point_key.to_string(),
            excerpt: one_line(excerpt),
            source: source.to_string(),
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "ts": self.ts,
            "signal": self.signal,
            "job_id": self.job_id,
            "cell_id": self.cell_id,
            "target_session": self.target_session,
            "point_key": self.point_key,
            "excerpt": self.excerpt,
            "source": self.source,
        })
    }

    fn from_value(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let signal = m.get("signal")?.as_str()?.to_string();
        if !EVENT_SIGNALS.contains(&signal.as_str()) {
            return None;
        }
        let id = m.get("id")?.as_str()?.to_string();
        if id.is_empty() {
            return None;
        }
        let ts = m.get("ts")?.as_str()?.to_string();
        let job_id = m.get("job_id")?.as_str()?.to_string();
        if job_id.is_empty() {
            return None;
        }
        let point_key = m.get("point_key")?.as_str()?.to_string();
        if point_key.is_empty() {
            return None;
        }
        let excerpt = m.get("excerpt")?.as_str()?.to_string();
        let source = m.get("source")?.as_str()?.to_string();
        let opt = |name: &str| {
            m.get(name).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
        };
        Some(Self {
            id,
            ts,
            signal,
            job_id,
            cell_id: opt("cell_id"),
            target_session: opt("target_session"),
            point_key,
            excerpt,
            source,
        })
    }

    pub(crate) fn line(&self) -> String {
        let cell = self.cell_id.as_deref().unwrap_or("-");
        format!(
            "- {} [{}] {} {} {} — {}",
            self.ts, self.signal, self.job_id, cell, self.point_key, self.excerpt
        )
    }
}

#[allow(dead_code)]
pub(crate) fn append_event(control: &Path, event: &Event) -> Result<(), String> {
    let cmd = "detector";
    if !EVENT_SIGNALS.contains(&event.signal.as_str()) {
        return Err(format!(
            "bee {cmd}: signal must be one of {}, got {:?}.",
            EVENT_SIGNALS.join(", "),
            event.signal
        ));
    }
    if normalise_point_key(cmd, Some(&event.point_key)).ok().as_deref()
        != Some(event.point_key.as_str())
    {
        return Err(format!(
            "bee {cmd}: point_key must be a slug of a-z, 0-9 and inner hyphens \
             ({MAX_POINT_KEY_CHARS} max), got {:?}.",
            event.point_key
        ));
    }
    let excerpt = one_line(&event.excerpt);
    if excerpt.is_empty() {
        return Err(format!("bee {cmd}: excerpt must not be empty."));
    }
    if excerpt.chars().count() > MAX_EXCERPT_CHARS {
        return Err(format!(
            "bee {cmd}: excerpt is {} characters; keep it to one sentence \
             ({MAX_EXCERPT_CHARS} max).",
            excerpt.chars().count()
        ));
    }
    let mut row = event.to_value();
    row["excerpt"] = Value::String(excerpt);
    if append_jsonl(&events_path(control), &row).is_err() {
        return Err(format!("bee {cmd}: could not append to the detector event store."));
    }
    Ok(())
}

pub(crate) fn read_events(control: &Path) -> Vec<Event> {
    let path = events_path(control);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        if js_trim(raw).is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(raw).ok().as_ref().and_then(Event::from_value) {
            Some(rec) => rows.push(rec),
            None => warn_corrupt_jsonl_line(&path, i + 1),
        }
    }
    rows
}

#[allow(dead_code)]
pub(crate) fn events_for_job(control: &Path, job_id: &str) -> Vec<Event> {
    read_events(control).into_iter().filter(|e| e.job_id == job_id).collect()
}

pub(crate) fn judged_event_ids(control: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    for row in read_observations(control).rows {
        out.extend(row.events);
    }
    for row in read_interventions(control).rows {
        out.extend(row.events);
    }
    out
}

struct EventsArgs {
    unjudged: bool,
    json: bool,
    pre_json: bool,
}

fn parse_events_args(tokens: &[OsString]) -> Option<EventsArgs> {
    let mut out = EventsArgs { unjudged: false, json: false, pre_json: false };
    for t in tokens {
        match t.to_str()? {
            "--json" => {
                out.json = true;
                out.pre_json = true;
            }
            "--unjudged" => out.unjudged = true,
            _ => return None,
        }
    }
    Some(out)
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "detector" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let rest = &args[2..];
    match verb {
        "events" => run_events(parse_events_args(rest)?, t0),
        "tick" => run_tick(parse_tick_args(rest)?, t0),
        _ => None,
    }
}

fn run_events(parsed: EventsArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "detector events";
    let Ok(cwd) = std::env::current_dir() else { return None };
    let root = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r.root,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, cmd, parsed.pre_json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, cmd, parsed.pre_json, t0)),
    };
    let control = control_root_path(&root);
    let drift = check_manifest_drift(&root);
    let rows = select_events(&control, parsed.unjudged);
    let text = events_text(&rows);
    let result = json!({ "events": rows.iter().map(Event::to_value).collect::<Vec<_>>() });
    Some(emit_success(&root, cmd, parsed.json, &drift, &result, &text, t0))
}

fn select_events(control: &Path, unjudged: bool) -> Vec<Event> {
    let rows = read_events(control);
    if !unjudged {
        return rows;
    }
    let judged = judged_event_ids(control);
    rows.into_iter().filter(|e| !judged.contains(&e.id)).collect()
}

fn events_text(rows: &[Event]) -> String {
    if rows.is_empty() {
        "No detector events.".to_string()
    } else {
        rows.iter().map(Event::line).collect::<Vec<_>>().join("\n")
    }
}

pub(crate) const BUDGET_THRESHOLD: f64 = 0.8;

const TOKENS_PER_JOB_KEY: &str = "tokens_per_job";

fn detector_state_dir(control: &Path) -> PathBuf {
    supervisor_dir(control).join("detector")
}

fn state_path(control: &Path, job_id: &str) -> PathBuf {
    detector_state_dir(control).join(format!("{job_id}.json"))
}

pub(crate) fn head_sha(cwd: &Path) -> Option<String> {
    let out = run_git(cwd, &["rev-parse", "HEAD"]);
    if out.status != Some(0) {
        return None;
    }
    let sha = js_trim(out.stdout.as_deref().unwrap_or("")).to_string();
    (!sha.is_empty()).then_some(sha)
}

fn is_checkout(cwd: &Path) -> bool {
    if !cwd.is_dir() {
        return false;
    }
    let out = run_git(cwd, &["rev-parse", "--is-inside-work-tree"]);
    out.status == Some(0) && js_trim(out.stdout.as_deref().unwrap_or("")) == "true"
}

pub(crate) fn excluded_path(path: &str) -> bool {
    path == ".bee"
        || path.starts_with(".bee/")
        || path == "docs/decisions"
        || path.starts_with("docs/decisions/")
}

pub(crate) fn looks_like_test_path(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').collect();
    if segments.iter().any(|s| *s == "tests" || *s == "spec") {
        return true;
    }
    let name = segments.last().copied().unwrap_or("");
    name.contains("_test.") || name.contains(".test.") || name.contains("_tests.")
}

pub(crate) fn path_key(path: &str) -> String {
    use sha2::{Digest, Sha256};
    let hex = format!("{:x}", Sha256::digest(path.as_bytes()));
    hex.chars().take(8).collect()
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut pending_hyphen = false;
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            if pending_hyphen && !out.is_empty() {
                out.push('-');
            }
            pending_hyphen = false;
            out.push(c);
        } else {
            pending_hyphen = true;
        }
    }
    out
}

fn collect_paths(raw: &str, out: &mut Vec<String>) {
    for line in raw.lines() {
        let path = js_trim(line).replace('\\', "/");
        if path.is_empty() || excluded_path(&path) || out.contains(&path) {
            continue;
        }
        out.push(path);
    }
}

pub(crate) fn changed_paths(cwd: &Path, base_sha: &str) -> Option<Vec<String>> {
    let diff = run_git(cwd, &["diff", "--name-only", base_sha]);
    if diff.status != Some(0) {
        return None;
    }
    let untracked = run_git(cwd, &["ls-files", "--others", "--exclude-standard"]);
    if untracked.status != Some(0) {
        return None;
    }
    let mut out = Vec::new();
    collect_paths(diff.stdout.as_deref().unwrap_or(""), &mut out);
    collect_paths(untracked.stdout.as_deref().unwrap_or(""), &mut out);
    out.sort();
    Some(out)
}

#[derive(Debug, Default)]
pub(crate) struct JobState {
    pub(crate) base_sha: Option<String>,
    pub(crate) changed_paths: Vec<String>,
}

fn read_state(control: &Path, job_id: &str) -> JobState {
    match read_json(&state_path(control, job_id)) {
        ReadJson::Parsed(Value::Object(m)) => JobState {
            base_sha: m
                .get("base_sha")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty()),
            changed_paths: m
                .get("changed_paths")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default(),
        },
        _ => JobState::default(),
    }
}

fn write_state(control: &Path, job_id: &str, base_sha: &str, changed: &[String]) {
    let dir = detector_state_dir(control);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let row = json!({ "base_sha": base_sha, "changed_paths": changed, "at": now_iso() });
    let _ = std::fs::write(state_path(control, job_id), format!("{row}\n"));
}

pub(crate) struct ContractReads {
    pub(crate) known_ids: Vec<String>,
    pub(crate) active: Vec<(String, Value)>,
    pub(crate) active_ids: Vec<String>,
    pub(crate) open_trigger_keys: Vec<String>,
}

fn load_contract_reads(control: &Path) -> Option<ContractReads> {
    let known_ids: Vec<String> = crate::verbs::decisions::decision_target_candidates(control)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let active = crate::verbs::decisions::active_decide_or_supersede_candidates(control).ok()?;
    let active_ids: Vec<String> = active.iter().map(|(id, _)| id.clone()).collect();
    let open_trigger_keys = crate::verbs::decisions::open_trigger_decision_keys(control);
    Some(ContractReads { known_ids, active, active_ids, open_trigger_keys })
}

pub(crate) fn contract_names(event: &Value) -> Vec<String> {
    let Some(Value::Array(tags)) = event.get("tags") else {
        return Vec::new();
    };
    tags.iter()
        .filter_map(|t| t.as_str())
        .filter_map(|t| js_trim(t).split_once(':'))
        .filter(|(ns, name)| ns.eq_ignore_ascii_case("contract") && !name.is_empty())
        .map(|(_, name)| name.to_string())
        .collect()
}

pub(crate) struct JobSnapshot {
    pub(crate) job_id: String,
    pub(crate) cell_id: Option<String>,
    pub(crate) target_session: Option<String>,
    pub(crate) job: Map<String, Value>,
    pub(crate) cell: Option<Map<String, Value>>,
    pub(crate) changed: Vec<String>,
}

impl JobSnapshot {
    fn event(&self, signal: &str, point_key: &str, excerpt: &str, source: &str) -> Event {
        Event::new(
            signal,
            &self.job_id,
            self.cell_id.as_deref(),
            self.target_session.as_deref(),
            point_key,
            excerpt,
            source,
        )
    }
}

fn parse_ms(value: Option<&Value>) -> Option<i64> {
    value
        .and_then(Value::as_str)
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp_millis())
}

pub(crate) fn rule_budget(snap: &JobSnapshot, tokens_per_job: Option<f64>, now_ms: i64) -> Vec<Event> {
    let mut out = Vec::new();
    let job = &snap.job;
    let started = parse_ms(job.get("continued_at")).or_else(|| parse_ms(job.get("created_at")));
    let ceiling = job.get("ceiling_secs").and_then(Value::as_f64).unwrap_or(0.0);
    if let Some(started) = started {
        let elapsed = (now_ms - started).max(0) as f64 / 1000.0;
        if ceiling > 0.0 && elapsed >= BUDGET_THRESHOLD * ceiling {
            out.push(snap.event(
                "budget-80",
                &format!("budget-80-ceiling-{}", snap.job_id),
                &format!(
                    "The job has used {:.0}s of its {:.0}s ceiling ({:.0}%).",
                    elapsed,
                    ceiling,
                    elapsed / ceiling * 100.0
                ),
                "job.json",
            ));
        }
    }
    if let Some(cell) = &snap.cell {
        let budgets = crate::verbs::cells::resolve_cell_budgets(cell);
        if let Ok(attempts) = crate::verbs::cells::attempts_since_budget_reset(cell) {
            let used = attempts.len() as f64 + 1.0;
            if budgets.max_claims > 0.0 && used >= BUDGET_THRESHOLD * budgets.max_claims {
                out.push(snap.event(
                    "budget-80",
                    &format!("budget-80-claims-{}", snap.job_id),
                    &format!(
                        "Claim {:.0} of {:.0} on cell {}.",
                        used,
                        budgets.max_claims,
                        snap.cell_id.as_deref().unwrap_or("-")
                    ),
                    "cell",
                ));
            }
        }
    }
    if let Some(budget) = tokens_per_job.filter(|b| *b > 0.0) {
        let total = job
            .get("usage")
            .and_then(Value::as_object)
            .and_then(|u| u.get("total_tokens"))
            .and_then(Value::as_f64);
        if let Some(total) = total
            && total >= BUDGET_THRESHOLD * budget {
                out.push(snap.event(
                    "budget-80",
                    &format!("budget-80-tokens-{}", snap.job_id),
                    &format!(
                        "The last finished round used {:.0} of the {:.0} tokens per job.",
                        total, budget
                    ),
                    "config",
                ));
            }
    }
    out
}

pub(crate) fn rule_contract(snap: &JobSnapshot, reads: &ContractReads) -> Vec<Event> {
    let mut out = Vec::new();
    let Some(cell) = &snap.cell else { return out };
    let Some(test_path) = snap.changed.iter().find(|p| looks_like_test_path(p)) else {
        return out;
    };
    let entries: Vec<String> = match cell.get("decisions") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(Value::as_str)
            .map(js_trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    for entry in entries {
        let Some(id) = crate::verbs::decisions::resolve_store_citation(&reads.known_ids, &entry)
        else {
            continue;
        };
        let status = crate::verbs::decisions::contract_status_over(
            &reads.active_ids,
            &reads.open_trigger_keys,
            &id,
        );
        if !matches!(status, crate::verbs::decisions::ContractStatus::Unsettled) {
            continue;
        }
        let Some((_, event)) = reads.active.iter().find(|(k, _)| *k == id) else { continue };
        for name in contract_names(event) {
            let short = crate::textutil::truncate_chars_head(&id, 8);
            out.push(snap.event(
                "test-on-unstable-contract",
                &format!("unstable-contract-{}-{}", slug(&name), snap.job_id),
                &format!(
                    "{test_path} changed while contract {name} (decision {short}) is still unsettled."
                ),
                "cell",
            ));
        }
    }
    out
}

pub(crate) fn rule_boundary(snap: &JobSnapshot) -> Vec<Event> {
    let mut out = Vec::new();
    let Some(cell) = &snap.cell else { return out };
    let Some(Value::Array(files)) = cell.get("files") else { return out };
    if files.is_empty() {
        return out;
    }
    for path in &snap.changed {
        if crate::verbs::cells::declared_covers(files, path) {
            continue;
        }
        out.push(snap.event(
            "boundary-approach",
            &format!("boundary-approach-{}-{}", snap.job_id, path_key(path)),
            &format!("{path} changed outside the cell's declared files."),
            "diff",
        ));
    }
    out
}

pub(crate) fn rule_self_correction(snap: &JobSnapshot, previous: &[String]) -> Vec<Event> {
    previous
        .iter()
        .filter(|p| !snap.changed.contains(p))
        .map(|path| {
            snap.event(
                "self-correction",
                &format!("self-correction-{}-{}", snap.job_id, path_key(path)),
                &format!("{path} left the job's changed set: it was changed earlier and now matches the base again."),
                "diff",
            )
        })
        .collect()
}

pub(crate) struct TickOutcome {
    pub(crate) fired: Vec<Event>,
    pub(crate) scanned: usize,
}

fn warn_job(job_id: &str, what: &str) {
    eprintln!("detector: job {job_id}: {what}; skipped");
}

fn tokens_per_job(control: &Path) -> Option<f64> {
    crate::state::read_config_value(control)
        .get("herding")
        .and_then(|h| h.get("budget"))
        .and_then(|b| b.get(TOKENS_PER_JOB_KEY))
        .and_then(Value::as_f64)
        .filter(|v| *v > 0.0)
}

fn mailbox_job_ids(bee_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(bee_dir.join("mailbox")) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    ids.sort();
    ids
}

pub(crate) fn tick_core(control: &Path) -> TickOutcome {
    let bee_dir = control.join(".bee");
    let now_ms = chrono::Utc::now().timestamp_millis();
    let tokens = tokens_per_job(control);
    let reads = load_contract_reads(control);
    let mut seen: HashSet<(String, String, String)> = read_events(control)
        .into_iter()
        .map(|e| (e.job_id, e.signal, e.point_key))
        .collect();
    let mut fired = Vec::new();
    let mut scanned = 0usize;
    for job_id in mailbox_job_ids(&bee_dir) {
        let job = match read_json(&mailbox::job_path(&bee_dir, &job_id)) {
            ReadJson::Parsed(Value::Object(m)) => m,
            ReadJson::Missing => continue,
            _ => {
                warn_job(&job_id, "job.json is unreadable");
                continue;
            }
        };
        let round = job
            .get("round")
            .and_then(Value::as_u64)
            .and_then(|r| u32::try_from(r).ok())
            .unwrap_or(1);
        if mailbox::result_path(&bee_dir, &job_id, round).exists() {
            continue;
        }
        let cwd = PathBuf::from(js_trim(job.get("cwd").and_then(Value::as_str).unwrap_or("")));
        if cwd.as_os_str().is_empty() || !is_checkout(&cwd) {
            warn_job(&job_id, "its cwd is missing or not a checkout");
            continue;
        }
        scanned += 1;
        let cell_id = job
            .get("cell_id")
            .and_then(Value::as_str)
            .map(js_trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let cell = cell_id
            .as_deref()
            .and_then(|id| crate::verbs::cells::read_cell(control, id).ok().flatten())
            .and_then(|v| v.as_object().cloned());
        let state = read_state(control, &job_id);
        let base = job
            .get("base_sha")
            .and_then(Value::as_str)
            .map(js_trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(state.base_sha.clone())
            .or_else(|| head_sha(&cwd));
        let Some(base) = base else {
            warn_job(&job_id, "its base commit cannot be read");
            continue;
        };
        let Some(changed) = changed_paths(&cwd, &base) else {
            warn_job(&job_id, &format!("the diff against base {base} failed"));
            continue;
        };
        let snap = JobSnapshot {
            job_id: job_id.clone(),
            cell_id,
            target_session: job
                .get("leader_session")
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|s| !s.is_empty()),
            job,
            cell,
            changed,
        };
        let mut candidates = rule_budget(&snap, tokens, now_ms);
        if let Some(reads) = &reads {
            candidates.extend(rule_contract(&snap, reads));
        }
        candidates.extend(rule_boundary(&snap));
        candidates.extend(rule_self_correction(&snap, &state.changed_paths));
        for event in candidates {
            let key = (event.job_id.clone(), event.signal.clone(), event.point_key.clone());
            if !seen.insert(key) {
                continue;
            }
            match append_event(control, &event) {
                Ok(()) => fired.push(event),
                Err(why) => eprintln!("detector: job {job_id}: {why}"),
            }
        }
        write_state(control, &job_id, &base, &snap.changed);
    }
    TickOutcome { fired, scanned }
}

pub(crate) fn tick_quiet(control: &Path) -> usize {
    tick_core(control).fired.len()
}

fn parse_tick_args(tokens: &[OsString]) -> Option<bool> {
    let mut json = false;
    for t in tokens {
        match t.to_str()? {
            "--json" => json = true,
            _ => return None,
        }
    }
    Some(json)
}

fn run_tick(use_json: bool, t0: Instant) -> Option<ExitCode> {
    let cmd = "detector tick";
    let Ok(cwd) = std::env::current_dir() else { return None };
    let root = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r.root,
        RootsWt::Unsupported(why) => {
            return Some(emit_unsupported_root(&cwd, cmd, use_json, t0, &why))
        }
        RootsWt::None => return Some(emit_no_root_error(&cwd, cmd, use_json, t0)),
    };
    let control = control_root_path(&root);
    let drift = check_manifest_drift(&root);
    let outcome = tick_core(&control);
    let mut lines: Vec<String> = outcome.fired.iter().map(Event::line).collect();
    lines.push(format!(
        "detector: scanned {} jobs, fired {}",
        outcome.scanned,
        outcome.fired.len()
    ));
    let result = json!({
        "fired": outcome.fired.iter().map(Event::to_value).collect::<Vec<_>>(),
        "scanned": outcome.scanned,
    });
    Some(emit_success(&root, cmd, use_json, &drift, &result, &lines.join("\n"), t0))
}
