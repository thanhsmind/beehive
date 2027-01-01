use super::filter;
use super::store::{hash, Mark, Store};
use crate::fsutil::{read_json, ReadJson};
use crate::hooks::session_close::{claude_projects_root, event_ms, read_jsonl, read_session_record};
use crate::hooks::session_preamble::active_decisions;
use crate::verbs::knowledge::{bundle_dir, collect_concepts, is_retired};
use crate::verbs::report_usage::find_session_transcript;
use crate::verbs::worktree::run_git;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const MARKER: &str = "bee-session-learning/1 packet ";
const LIVE_SECS: u64 = 30 * 60;
const PATCH_CHARS: usize = 8000;
const MAX_PAGES: usize = 4;
pub(super) const DEFAULT_MAX_BYTES: usize = 60000;

#[derive(Serialize, Deserialize, Clone, Default)]
pub(super) struct Source {
    pub(super) id: String,
    pub(super) role: String,
    pub(super) origin: String,
    pub(super) at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) job: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) delivered: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) sha256: Option<String>,
    pub(super) text: String,
}

#[derive(Serialize, Deserialize, Default)]
pub(super) struct Packet {
    pub(super) schema: String,
    pub(super) id: String,
    pub(super) feature: String,
    pub(super) base_revision: u64,
    pub(super) records_sent: BTreeMap<String, String>,
    pub(super) marks: BTreeMap<String, Mark>,
    pub(super) sources: Vec<Source>,
    pub(super) stale: Vec<String>,
    pub(super) left: BTreeMap<String, usize>,
    pub(super) skipped: BTreeMap<String, usize>,
    pub(super) dropped: BTreeMap<String, usize>,
    pub(super) filtered: BTreeMap<String, usize>,
    pub(super) unparseable: usize,
    pub(super) rewritten: Vec<String>,
}

fn count(map: &mut BTreeMap<String, usize>, key: &str) {
    *map.entry(key.to_string()).or_default() += 1;
}

struct Job {
    id: String,
    feature: Option<String>,
    leader: Option<String>,
    upkeep: bool,
    transcript: Option<PathBuf>,
}

fn text_of<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn jobs(main: &Path, store: &Store) -> Vec<Job> {
    let Ok(entries) = std::fs::read_dir(main.join(".bee").join("mailbox")) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter()
        .filter_map(|dir| {
            let ReadJson::Parsed(job) = read_json(&dir.join("job.json")) else { return None };
            let id = dir.file_name()?.to_string_lossy().into_owned();
            let marked = text_of(&job, "task").is_some_and(|t| t.lines().any(|l| l.starts_with(MARKER)));
            let ran = store.runs.iter().any(|r| text_of(r, "job_id") == Some(id.as_str()));
            let transcript = match read_json(&dir.join("activity.json")) {
                ReadJson::Parsed(activity) => text_of(&activity, "transcript_path").map(PathBuf::from),
                _ => None,
            };
            Some(Job {
                feature: text_of(&job, "feature").map(str::to_string),
                leader: text_of(&job, "leader_session").map(str::to_string),
                upkeep: marked || ran || text_of(&job, "feature") == Some(super::UPKEEP_FEATURE),
                transcript,
                id,
            })
        })
        .collect()
}

pub(super) enum Role {
    Leader { rows: Option<Vec<(f64, Option<String>)>> },
    Worker { job: String },
}

pub(super) struct Bound {
    pub(super) sid: String,
    pub(super) path: PathBuf,
    pub(super) role: Role,
}

impl Bound {
    pub(super) fn covers(&self, feature: &str, at: Option<f64>) -> Result<(), &'static str> {
        let Role::Leader { rows: Some(rows) } = &self.role else { return Ok(()) };
        let row = at.and_then(|at| rows.iter().filter(|(t, _)| *t <= at).max_by(|a, b| a.0.total_cmp(&b.0)));
        match row {
            None => Err("no_activity_row"),
            Some((_, Some(named))) if named == feature => Ok(()),
            Some(_) => Err("other_feature"),
        }
    }
}

#[derive(Default)]
pub(super) struct Binding {
    pub(super) sessions: Vec<Bound>,
    pub(super) skipped: BTreeMap<String, usize>,
}

fn activity_rows(main: &Path, sid: &str) -> Vec<(f64, Option<String>)> {
    read_jsonl(&main.join(".bee").join("sessions").join(format!("{sid}.activity.jsonl")))
        .iter()
        .filter_map(|row| Some((event_ms_of(row, "at")?, text_of(row, "feature").map(str::to_string))))
        .collect()
}

fn event_ms_of(row: &Value, key: &str) -> Option<f64> {
    crate::hooks::session_close::js_date_parse(row.get(key)?.as_str()?)
}

fn other_runtime(path: &Path) -> Option<&'static str> {
    let shown = path.to_string_lossy();
    if path.starts_with(claude_projects_root()) || shown.contains("/.claude/projects/") {
        None
    } else if shown.contains("/.codex/") {
        Some("runtime_codex")
    } else if shown.contains("/.pi/") {
        Some("runtime_pi")
    } else {
        Some("runtime_unknown")
    }
}

fn unfinished(main: &Path, sid: &str, path: &Path) -> Option<&'static str> {
    let caller = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
    if caller.as_deref() == Some(sid) || crate::session_identity::env_session_id().as_deref() == Some(sid) {
        return Some("calling_session");
    }
    let record = read_session_record(main, sid);
    let stamp = |key: &str| record.as_ref().and_then(|r| r.get(key)).and_then(Value::as_str);
    if stamp("closed_at").is_some_and(|closed| stamp("revived_at").is_none_or(|revived| revived <= closed)) {
        return None;
    }
    let fresh = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_none_or(|age| age.as_secs() < LIVE_SECS);
    fresh.then_some("live_session")
}

pub(super) fn bind(main: &Path, feature: &str, store: &Store, include_live: bool) -> Binding {
    let jobs = jobs(main, store);
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let worker_ids: HashSet<String> = jobs.iter().filter_map(|j| j.transcript.as_deref().map(stem)).collect();
    let mut leaders: BTreeMap<String, ()> = jobs
        .iter()
        .filter(|j| !j.upkeep && j.feature.as_deref() == Some(feature))
        .filter_map(|j| j.leader.clone().map(|l| (l, ())))
        .collect();
    if let Ok(entries) = std::fs::read_dir(main.join(".bee").join("sessions")) {
        for name in entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()) {
            let Some(sid) = name.strip_suffix(".json") else { continue };
            if read_session_record(main, sid).is_some_and(|r| r.get("lane").and_then(Value::as_str) == Some(feature)) {
                leaders.insert(sid.to_string(), ());
            }
        }
    }

    let mut binding = Binding::default();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add = |binding: &mut Binding, sid: String, path: Option<PathBuf>, role: Role| {
        let Some(path) = path.filter(|p| p.is_file()) else { return count(&mut binding.skipped, "no_transcript") };
        if !seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())) {
            return;
        }
        if let Some(reason) = other_runtime(&path) {
            return count(&mut binding.skipped, reason);
        }
        if !include_live && let Some(reason) = unfinished(main, &sid, &path) {
            return count(&mut binding.skipped, reason);
        }
        binding.sessions.push(Bound { sid, path, role });
    };

    for sid in leaders.into_keys().filter(|sid| !worker_ids.contains(sid)) {
        let path = read_session_record(main, &sid)
            .and_then(|r| r.get("transcript_path").and_then(Value::as_str).map(PathBuf::from))
            .filter(|p| p.is_file())
            .or_else(|| find_session_transcript(&claude_projects_root(), &sid));
        let single = jobs
            .iter()
            .filter(|j| !j.upkeep && j.leader.as_deref() == Some(sid.as_str()))
            .all(|j| j.feature.as_deref() == Some(feature));
        let rows = (!single).then(|| activity_rows(main, &sid));
        add(&mut binding, sid, path, Role::Leader { rows });
    }
    for job in jobs.iter().filter(|j| !j.upkeep && j.feature.as_deref() == Some(feature)) {
        let sid = job.transcript.as_deref().map(stem).unwrap_or_default();
        add(&mut binding, sid, job.transcript.clone(), Role::Worker { job: job.id.clone() });
    }
    binding
}

pub(super) struct Turn {
    pub(super) source: Source,
    pub(super) at_ms: f64,
    pub(super) offset: usize,
}

impl Turn {
    pub(super) fn owner(&self) -> bool {
        self.source.role == "owner_channel"
    }
}

fn strip_reminders(text: &str) -> String {
    const OPEN: &str = "<system-reminder>";
    const CLOSE: &str = "</system-reminder>";
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        out.push_str(&rest[..start]);
        rest = rest[start..].find(CLOSE).map_or("", |end| &rest[start + end + CLOSE.len()..]);
    }
    out.push_str(rest);
    out.trim().to_string()
}

fn blocks_text(event: &Value) -> Option<String> {
    match event.get("message")?.get("content")? {
        Value::String(text) => Some(text.clone()),
        Value::Array(blocks) => {
            if blocks.iter().any(|b| text_of(b, "type") == Some("tool_result")) {
                return None;
            }
            let texts: Vec<&str> = blocks
                .iter()
                .filter(|b| text_of(b, "type") == Some("text"))
                .filter_map(|b| text_of(b, "text"))
                .collect();
            Some(texts.join("\n"))
        }
        _ => None,
    }
}

fn user_text(event: &Value) -> Option<String> {
    let flag = |key: &str| event.get(key).and_then(Value::as_bool).unwrap_or(false);
    let injected = event.get("origin").and_then(|o| text_of(o, "kind")) == Some("task-notification")
        || text_of(event, "promptSource") == Some("system");
    if flag("isMeta") || flag("isCompactSummary") || injected {
        return None;
    }
    let text = strip_reminders(&blocks_text(event)?);
    const NOT_WORDS: [&str; 7] = [
        "<task-notification",
        "<local-command",
        "<command-name>",
        "<command-message>",
        "<user-prompt-submit-hook",
        "[Request interrupted",
        "Caveat:",
    ];
    (!text.is_empty() && !NOT_WORDS.iter().any(|p| text.starts_with(p))).then_some(text)
}

pub(super) struct Line {
    pub(super) offset: usize,
    pub(super) event: Value,
}

pub(super) struct Transcript {
    pub(super) bytes: Vec<u8>,
    pub(super) lines: Vec<Line>,
    pub(super) unparseable: usize,
}

pub(super) fn read_transcript(path: &Path) -> Transcript {
    let mut bytes = std::fs::read(path).unwrap_or_default();
    bytes.truncate(bytes.iter().rposition(|b| *b == b'\n').map_or(0, |at| at + 1));
    let mut lines = Vec::new();
    let mut unparseable = 0;
    let mut offset = 0;
    for raw in bytes.split_inclusive(|b| *b == b'\n') {
        if !raw.trim_ascii().is_empty() {
            match serde_json::from_slice::<Value>(raw) {
                Ok(event) => lines.push(Line { offset, event }),
                Err(_) => unparseable += 1,
            }
        }
        offset += raw.len();
    }
    Transcript { bytes, lines, unparseable }
}

fn short(id: &str) -> String {
    id.chars().take(8).collect()
}

pub(super) fn turns(feature: &str, bound: &Bound, transcript: &Transcript, dropped: &mut BTreeMap<String, usize>) -> Vec<Turn> {
    let mut out = Vec::new();
    for line in &transcript.lines {
        let event = &line.event;
        if event.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let (role, origin, text) = match (text_of(event, "type"), &bound.role) {
            (Some("user"), Role::Leader { .. }) => {
                let Some(text) = user_text(event) else { continue };
                let typed = text_of(event, "promptSource") == Some("typed")
                    || event.get("origin").and_then(|o| text_of(o, "kind")) == Some("human");
                ("owner_channel", if typed { "typed" } else { "relayed" }, text)
            }
            (Some("assistant"), _) => {
                let text = strip_reminders(&blocks_text(event).unwrap_or_default());
                if text.is_empty() {
                    continue;
                }
                ("agent", "agent", text)
            }
            _ => continue,
        };
        let at_ms = event_ms(event);
        if let Err(reason) = bound.covers(feature, at_ms) {
            count(dropped, reason);
            continue;
        }
        let uuid = text_of(event, "uuid").map(short).unwrap_or_else(|| line.offset.to_string());
        let job = match &bound.role {
            Role::Worker { job } => Some(job.clone()),
            Role::Leader { .. } => None,
        };
        out.push(Turn {
            source: Source {
                id: format!("T-{}-{uuid}", short(&bound.sid)),
                role: role.to_string(),
                origin: origin.to_string(),
                at: text_of(event, "timestamp").unwrap_or_default().to_string(),
                session: Some(bound.sid.clone()),
                job,
                text,
                ..Source::default()
            },
            at_ms: at_ms.unwrap_or_default(),
            offset: line.offset,
        });
    }
    if matches!(bound.role, Role::Worker { .. }) {
        out = out.pop().into_iter().collect();
    }
    out
}

fn mark_at(path: &Path, bytes: &[u8], offset: usize) -> Mark {
    let prefix = &bytes[..offset];
    let last = prefix.split_inclusive(|b| *b == b'\n').next_back().unwrap_or_default();
    Mark {
        path: path.display().to_string(),
        offset: offset as u64,
        line_hash: hash(last),
        prefix_hash: hash(prefix),
    }
}

fn mark_holds(mark: &Mark, path: &Path, bytes: &[u8]) -> bool {
    let offset = mark.offset as usize;
    if offset > bytes.len() {
        return false;
    }
    let now = mark_at(path, bytes, offset);
    now.line_hash == mark.line_hash && now.prefix_hash == mark.prefix_hash
}

pub(super) fn delivered(main: &Path, commit: Option<&str>) -> &'static str {
    let Some(sha) = commit.filter(|c| c.len() >= 7 && c.chars().all(|c| c.is_ascii_hexdigit())) else { return "unknown" };
    match run_git(main, &["merge-base", "--is-ancestor", sha, "main"]).status {
        Some(0) => "yes",
        Some(1) => "no",
        _ => "unknown",
    }
}

pub(super) fn cells_of(main: &Path, feature: &str) -> Vec<Value> {
    let cells = main.join(".bee").join("cells");
    let mut files: Vec<PathBuf> = [cells.clone(), cells.join("archive").join(feature)]
        .iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flat_map(|entries| entries.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|file| match read_json(file) {
            ReadJson::Parsed(cell) => Some(cell),
            _ => None,
        })
        .filter(|c| text_of(c, "feature") == Some(feature))
        .collect()
}

pub(super) fn decision_rows(main: &Path, feature: &str) -> Vec<Value> {
    active_decisions(main, None)
        .into_iter()
        .filter(|row| text_of(row, "feature") == Some(feature))
        .collect()
}

pub(super) fn decision_id(row: &Value) -> String {
    format!("D-{}", short(text_of(row, "id").unwrap_or_default()))
}

fn names(text: &str, feature: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '-';
    text.match_indices(feature).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(part) && !text[at + feature.len()..].chars().next().is_some_and(part)
    })
}

fn pages(main: &Path, feature: &str) -> Vec<Source> {
    let Some(dir) = bundle_dir(main) else { return Vec::new() };
    let mut concepts = collect_concepts(&dir).unwrap_or_default();
    concepts.sort_by(|a, b| a.path.cmp(&b.path));
    concepts
        .iter()
        .filter(|c| !is_retired(&c.data))
        .filter_map(|c| {
            let text = std::fs::read_to_string(dir.join(&c.path)).ok()?;
            if !names(&text, feature) {
                return None;
            }
            let path = format!("docs/knowledge/{}", c.path);
            Some(Source {
                id: format!("P-{path}"),
                role: "page".to_string(),
                origin: "record".to_string(),
                path: Some(path),
                sha256: Some(hash(text.as_bytes())),
                text,
                ..Source::default()
            })
        })
        .take(MAX_PAGES)
        .collect()
}

pub(super) fn records(main: &Path, feature: &str) -> Vec<Source> {
    let mut out: Vec<Source> = decision_rows(main, feature)
        .iter()
        .map(|row| {
            let part = |key: &str| text_of(row, key).unwrap_or_default();
            Source {
                id: decision_id(row),
                role: "record".to_string(),
                origin: "record".to_string(),
                at: part("date").to_string(),
                text: format!("{}\n{}", part("decision"), part("rationale")).trim().to_string(),
                ..Source::default()
            }
        })
        .collect();

    let cells: Vec<Value> = cells_of(main, feature)
        .into_iter()
        .filter(|c| text_of(c, "status") == Some("capped"))
        .collect();
    let mut code = Vec::new();
    let mut seen = HashSet::new();
    for cell in &cells {
        let trace = cell.get("trace").cloned().unwrap_or(Value::Null);
        let commit = trace.get("report").and_then(|r| text_of(r, "commit"));
        let state = delivered(main, commit);
        let mut text = format!("{}\n{}", text_of(cell, "id").unwrap_or_default(), text_of(cell, "title").unwrap_or_default());
        for key in ["outcome", "deviations", "friction"] {
            match trace.get(key) {
                Some(Value::String(s)) if !s.is_empty() => text.push_str(&format!("\n{key}: {s}")),
                Some(Value::Array(items)) => {
                    for s in items.iter().filter_map(Value::as_str) {
                        text.push_str(&format!("\n{key}: {s}"));
                    }
                }
                _ => {}
            }
        }
        out.push(Source {
            id: format!("C-{}", text_of(cell, "id").unwrap_or_default()),
            role: "cell".to_string(),
            origin: "record".to_string(),
            at: text_of(&trace, "capped_at").unwrap_or_default().to_string(),
            commit: commit.map(str::to_string),
            delivered: Some(state.to_string()),
            text,
            ..Source::default()
        });
        let Some(sha) = commit.filter(|c| c.len() >= 7 && c.chars().all(|c| c.is_ascii_hexdigit())) else { continue };
        if !seen.insert(sha.to_string()) {
            continue;
        }
        let shown = run_git(main, &["show", "--no-color", "--format=%cI%n%s", sha, "--"]);
        let Some(patch) = shown.stdout.filter(|_| shown.status == Some(0)) else { continue };
        let (at, patch) = patch.split_once('\n').unwrap_or_default();
        code.push(Source {
            id: format!("G-{}", sha.chars().take(10).collect::<String>()),
            role: if state == "yes" { "code" } else { "proposal" }.to_string(),
            origin: "git".to_string(),
            at: at.to_string(),
            commit: Some(sha.to_string()),
            delivered: Some(state.to_string()),
            text: patch.chars().take(PATCH_CHARS).collect(),
            ..Source::default()
        });
    }
    out.extend(code);
    out.extend(pages(main, feature));
    out
}

fn sent_hash(record: &Source) -> String {
    hash(json!([record.delivered, record.text]).to_string().as_bytes())
}

fn size_of(source: &Source) -> usize {
    serde_json::to_string(source).map_or(0, |s| s.len())
}

fn priors(store: &Store, stale: &[String]) -> Vec<Source> {
    store
        .proposals
        .iter()
        .filter(|p| text_of(p, "status") == Some("pending_owner"))
        .filter_map(|p| {
            let id = text_of(p, "id").filter(|id| !stale.iter().any(|s| s == id))?;
            let mut text = text_of(p, "claim")?.to_string();
            for quote in p.get("evidence").and_then(Value::as_array).into_iter().flatten().filter_map(|e| text_of(e, "quote")) {
                text.push('\n');
                text.push_str(quote);
            }
            Some(Source {
                id: id.to_string(),
                role: "prior".to_string(),
                origin: "record".to_string(),
                at: text_of(p, "created_at").unwrap_or_default().to_string(),
                text,
                ..Source::default()
            })
        })
        .collect()
}

pub(super) struct Gathered {
    pub(super) packet: Packet,
    pub(super) new: bool,
    pub(super) needs_model: bool,
}

struct Session {
    sid: String,
    path: PathBuf,
    bytes: Vec<u8>,
    stop: usize,
}

fn take_owners(turns: Vec<(usize, Turn)>, limit: usize, used: &mut usize, placed: &mut Vec<Source>) -> Vec<(usize, Turn)> {
    let mut held = HashSet::new();
    let mut waiting = Vec::new();
    for (index, turn) in turns {
        let size = size_of(&turn.source);
        if held.contains(&index) || *used + size > limit {
            held.insert(index);
            waiting.push((index, turn));
        } else {
            *used += size;
            placed.push(turn.source);
        }
    }
    waiting
}

pub(super) fn gather(main: &Path, feature: &str, store: &Store, max_bytes: usize) -> Gathered {
    let binding = bind(main, feature, store, false);
    let mut packet = Packet {
        schema: super::store::SCHEMA.to_string(),
        feature: feature.to_string(),
        base_revision: store.revision,
        skipped: binding.skipped,
        ..Packet::default()
    };
    let mut sessions = Vec::new();
    let mut fresh: Vec<(usize, Turn)> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let mut owner_texts: Vec<String> = Vec::new();
    let mut scanned = HashSet::new();
    for bound in &binding.sessions {
        let transcript = read_transcript(&bound.path);
        packet.unparseable += transcript.unparseable;
        let start = match store.marks.get(&bound.sid) {
            Some(mark) if mark_holds(mark, &bound.path, &transcript.bytes) => mark.offset as usize,
            Some(_) => {
                packet.rewritten.push(bound.sid.clone());
                0
            }
            None => 0,
        };
        let index = sessions.len();
        scanned.insert(bound.sid.clone());
        for turn in turns(feature, bound, &transcript, &mut packet.dropped) {
            texts.push(turn.source.text.clone());
            if turn.owner() {
                owner_texts.push(turn.source.text.clone());
            }
            if turn.offset >= start {
                fresh.push((index, turn));
            }
        }
        let stop = transcript.bytes.len();
        sessions.push(Session { sid: bound.sid.clone(), path: bound.path.clone(), bytes: transcript.bytes, stop });
    }

    let records = records(main, feature);
    if !packet.rewritten.is_empty() {
        texts.extend(records.iter().map(|s| s.text.clone()));
        packet.stale = store
            .proposals
            .iter()
            .filter(|p| text_of(p, "status") == Some("pending_owner"))
            .filter(|p| {
                p.get("evidence").and_then(Value::as_array).into_iter().flatten().any(|e| {
                    if text_of(e, "role") == Some("prior") {
                        return false;
                    }
                    let read = text_of(e, "session").is_none_or(|sid| scanned.contains(sid));
                    let quote = text_of(e, "quote").unwrap_or_default();
                    let held = if text_of(e, "role") == Some("owner_channel") { &owner_texts } else { &texts };
                    read && !held.iter().any(|t| t.contains(quote))
                })
            })
            .filter_map(|p| text_of(p, "id").map(str::to_string))
            .collect();
    }

    let mut kept_turns = Vec::new();
    for (index, turn) in fresh {
        match filter::hit(&turn.source.text, turn.owner()) {
            Some(rule) => count(&mut packet.filtered, rule),
            None if size_of(&turn.source) > max_bytes => count(&mut packet.dropped, "too_large"),
            None => kept_turns.push((index, turn)),
        }
    }
    kept_turns.sort_by(|a, b| a.1.at_ms.total_cmp(&b.1.at_ms));

    let mut ids = HashSet::new();
    let mut due = Vec::new();
    for record in records {
        let sent = sent_hash(&record);
        if !ids.insert(record.id.clone()) || store.records_sent.get(&record.id) == Some(&sent) {
            continue;
        }
        match filter::hit(&record.text, false) {
            Some(rule) => count(&mut packet.filtered, rule),
            None if size_of(&record) > max_bytes => count(&mut packet.dropped, "too_large"),
            None => {
                due.push((record, sent));
                continue;
            }
        }
        packet.records_sent.insert(record.id, sent);
    }
    let new = !kept_turns.is_empty() || !due.is_empty() || !packet.stale.is_empty();

    let (owner, agent): (Vec<_>, Vec<_>) = kept_turns.into_iter().partition(|(_, t)| t.owner());
    let reserved = due.iter().map(|(record, _)| size_of(record)).sum::<usize>().min(max_bytes / 2);
    let mut used = 0;
    let mut owners = Vec::new();
    let waiting = take_owners(owner, max_bytes - reserved, &mut used, &mut owners);
    let mut placed_records = Vec::new();
    for (record, sent) in due {
        let size = size_of(&record);
        if used + size > max_bytes {
            count(&mut packet.left, &record.role);
            continue;
        }
        used += size;
        packet.records_sent.insert(record.id.clone(), sent);
        placed_records.push(record);
    }
    for (index, turn) in take_owners(waiting, max_bytes, &mut used, &mut owners) {
        sessions[index].stop = sessions[index].stop.min(turn.offset);
        count(&mut packet.left, &turn.source.role);
    }
    owners.sort_by(|a, b| a.at.cmp(&b.at));

    let mut room = (max_bytes - used).min(max_bytes / 4);
    let mut earlier = Vec::new();
    for prior in priors(store, &packet.stale).into_iter().rev() {
        let size = size_of(&prior);
        match filter::hit(&prior.text, false) {
            Some(rule) => count(&mut packet.filtered, rule),
            None if size > room => count(&mut packet.left, &prior.role),
            None => {
                room -= size;
                used += size;
                earlier.push(prior);
            }
        }
    }
    earlier.reverse();

    let mut agents = Vec::new();
    for (index, turn) in agent.into_iter().rev() {
        let size = size_of(&turn.source);
        if turn.offset >= sessions[index].stop || used + size > max_bytes {
            count(&mut packet.left, &turn.source.role);
            continue;
        }
        used += size;
        agents.push(turn.source);
    }
    agents.reverse();

    let needs_model = !(owners.is_empty() && placed_records.is_empty() && agents.is_empty());
    packet.sources = [owners, placed_records, earlier, agents].concat();
    for session in sessions {
        packet.marks.insert(session.sid, mark_at(&session.path, &session.bytes, session.stop));
    }
    packet.id = hash(
        serde_json::to_string(&(&packet.feature, packet.base_revision, &packet.sources, &packet.records_sent))
            .unwrap_or_default()
            .as_bytes(),
    )
    .chars()
    .take(12)
    .collect();
    Gathered { packet, new, needs_model }
}
