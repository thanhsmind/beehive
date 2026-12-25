use crate::fsutil::append_jsonl;
use serde::Serialize;
use std::cell::RefCell;
use std::path::Path;

pub(crate) const SCHEMA: &str = "bee-error/1";
pub(crate) const UNCLASSIFIED: &str = "unclassified";
const DETAIL_MAX_CHARS: usize = 200;
const SLUG_MAX_WORDS: usize = 6;
const FINGERPRINT_HEX: usize = 12;
const REFUSED_MARK: &str = "refused — ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code)]
pub(crate) enum Source {
    CliRefusal,
    GuardDeny,
    HookCrash,
    ToolFailure,
    WorkerStatus,
    JobStall,
    Detector,
    StopBlock,
}

impl Source {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Source::CliRefusal => "cli-refusal",
            Source::GuardDeny => "guard-deny",
            Source::HookCrash => "hook-crash",
            Source::ToolFailure => "tool-failure",
            Source::WorkerStatus => "worker-status",
            Source::JobStall => "job-stall",
            Source::Detector => "detector",
            Source::StopBlock => "stop-block",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ErrorEvent {
    pub schema: &'static str,
    pub ts: String,
    pub source: Source,
    pub code: String,
    pub surface: String,
    pub fingerprint: String,
    pub feature: Option<String>,
    pub cell: Option<String>,
    pub session: Option<String>,
    pub role: Option<String>,
    pub job: Option<String>,
    pub detail: Option<String>,
}

impl ErrorEvent {
    pub(crate) fn new(ts: &str, source: Source, code: &str, surface: &str) -> Self {
        ErrorEvent {
            schema: SCHEMA,
            ts: ts.to_string(),
            source,
            code: code.to_string(),
            surface: surface.to_string(),
            fingerprint: fingerprint(source, code, surface),
            feature: None,
            cell: None,
            session: None,
            role: None,
            job: None,
            detail: None,
        }
    }
}

pub(crate) fn fingerprint(source: Source, code: &str, surface: &str) -> String {
    let joined = format!("{}\0{}\0{}", source.as_str(), code, surface);
    let mut hex = crate::devtools::sha256_hex(joined.as_bytes());
    hex.truncate(FINGERPRINT_HEX);
    hex
}

pub(crate) struct CriticalSignature {
    pub(crate) id: String,
    regex: regex::Regex,
}

impl CriticalSignature {
    pub(crate) fn compile(id: &str, pattern: &str) -> Option<Self> {
        Some(CriticalSignature { id: id.to_string(), regex: regex::Regex::new(pattern).ok()? })
    }
}

pub(crate) fn matching_pattern<'a>(signatures: &'a [CriticalSignature], text: &str) -> Option<&'a str> {
    signatures.iter().find(|s| s.regex.is_match(text)).map(|s| s.id.as_str())
}

pub(crate) fn redact_detail(text: &str) -> String {
    let redacted: Vec<&str> = text
        .split_whitespace()
        .map(|token| if crate::verbs::feedback::has_secret(token) { "[redacted]" } else { token })
        .collect();
    redacted.join(" ").chars().take(DETAIL_MAX_CHARS).collect()
}

fn snake_code_at(text: &str, open: usize) -> Option<String> {
    let rest = &text[open + 1..];
    let inner = &rest[..rest.find(']')?];
    let lower = inner.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let upper = inner.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let shaped = inner.contains('_') && inner.starts_with(|c: char| c.is_ascii_alphabetic());
    (shaped && (lower || upper)).then(|| inner.to_ascii_lowercase())
}

fn first_snake_code(text: &str) -> Option<String> {
    text.match_indices('[').find_map(|(open, _)| snake_code_at(text, open))
}

fn strip_quoted(clause: &str) -> String {
    let mut out = String::with_capacity(clause.len());
    let mut closing: Option<char> = None;
    for c in clause.chars() {
        match closing {
            Some(q) if c == q => {
                closing = None;
                out.push(' ');
            }
            Some(_) => {}
            None if matches!(c, '"' | '`' | '“') => closing = Some(if c == '“' { '”' } else { c }),
            None => out.push(c),
        }
    }
    out
}

fn slug_word(token: &str) -> Option<String> {
    let word = token.trim_matches(|c: char| !c.is_alphanumeric());
    let keep = !word.is_empty()
        && word.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
        && !word.starts_with('-')
        && !word.ends_with('-');
    keep.then(|| word.to_ascii_lowercase().replace('-', "_"))
}

fn clause_end(rest: &str) -> &str {
    let line = rest.split(['\n', ';']).next().unwrap_or("");
    let cut = [". ", ": "].iter().filter_map(|stop| line.find(stop)).min().unwrap_or(line.len());
    line[..cut].trim_end_matches('.')
}

fn refused_slug(text: &str) -> Option<String> {
    let start = text.find(REFUSED_MARK)? + REFUSED_MARK.len();
    let clause = clause_end(&text[start..]);
    let words: Vec<String> = strip_quoted(clause)
        .split_whitespace()
        .filter_map(slug_word)
        .take(SLUG_MAX_WORDS)
        .collect();
    (!words.is_empty()).then(|| words.join("_"))
}

fn is_identifier_token(lead: &str) -> bool {
    !lead.is_empty() && lead.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn lead_label_slug(text: &str, surface: &str) -> Option<String> {
    if text.contains(REFUSED_MARK) {
        return None;
    }
    let body = match text.split_once(": ") {
        Some((lead, rest))
            if lead == surface
                || lead.strip_prefix("bee ") == Some(surface)
                || is_identifier_token(lead) =>
        {
            rest
        }
        _ => text,
    };
    let words: Vec<String> = strip_quoted(clause_end(body))
        .split_whitespace()
        .filter(|token| !token.contains('-'))
        .filter_map(slug_word)
        .take(SLUG_MAX_WORDS)
        .collect();
    (!words.is_empty()).then(|| words.join("_"))
}

pub(crate) fn code_from_text(text: &str, surface: &str) -> String {
    first_snake_code(text)
        .or_else(|| refused_slug(text))
        .or_else(|| lead_label_slug(text, surface))
        .unwrap_or_else(|| UNCLASSIFIED.to_string())
}

thread_local! {
    static REFUSAL: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub(crate) fn note_refusal(text: &str) {
    REFUSAL.with(|slot| *slot.borrow_mut() = Some(text.to_string()));
}

pub(crate) fn note_emitted_refusal(result: &serde_json::Value, text: &str) {
    let reason = result.get("reason").and_then(serde_json::Value::as_str).filter(|r| !r.is_empty());
    match reason {
        Some(reason) => {
            let fix = result.get("fix").and_then(serde_json::Value::as_str).unwrap_or("");
            note_refusal(&format!("[{reason}] {fix}"));
        }
        None => note_refusal(text),
    }
}

pub(crate) fn take_refusal() -> Option<String> {
    REFUSAL.with(|slot| slot.borrow_mut().take())
}

pub(crate) fn record(root: &Path, event: &ErrorEvent) {
    record_with_job(root, event, std::env::var("BEE_HERDING_JOB_ID").ok().as_deref());
}

fn record_with_job(root: &Path, event: &ErrorEvent, env_job: Option<&str>) {
    let Ok(mut row) = serde_json::to_value(event) else { return };
    if event.job.is_none()
        && let Some(job) = env_job.filter(|j| !j.is_empty())
    {
        row["job"] = serde_json::Value::String(job.to_string());
    }
    let _ = append_jsonl(&root.join(".bee").join("logs").join("errors.jsonl"), &row);
}

pub(crate) fn cli_refusal(
    ts: &str,
    cmd: &str,
    refusal: Option<&str>,
    feature: Option<String>,
    session: Option<String>,
) -> ErrorEvent {
    let text = refusal.unwrap_or("");
    let mut event = ErrorEvent::new(ts, Source::CliRefusal, &code_from_text(text, cmd), cmd);
    event.feature = feature;
    event.session = session;
    event.detail = refusal.map(redact_detail).filter(|d| !d.is_empty());
    event
}

fn screaming_code(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .find(|w| w.contains('_') && w.len() > 3 && w.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(str::to_ascii_lowercase)
}

fn guard_kind(text: &str) -> Option<String> {
    let end = [" denied", ":"].iter().filter_map(|stop| text.find(stop)).min()?;
    let head = text[..end].trim();
    let head = head.strip_prefix("bee ").unwrap_or(head);
    let words: Vec<String> = head.split_whitespace().filter_map(slug_word).take(SLUG_MAX_WORDS).collect();
    (!words.is_empty()).then(|| words.join("_"))
}

pub(crate) fn guard_code(text: &str) -> String {
    screaming_code(text)
        .or_else(|| first_snake_code(text))
        .or_else(|| guard_kind(text))
        .unwrap_or_else(|| UNCLASSIFIED.to_string())
}

pub(crate) fn guard_deny(ts: &str, hook: &str, code: Option<&str>, text: &str, session: Option<&str>) -> ErrorEvent {
    let code = code.map(str::to_string).unwrap_or_else(|| guard_code(text));
    let mut event = ErrorEvent::new(ts, Source::GuardDeny, &code, hook);
    event.session = session.map(str::to_string);
    event.detail = Some(redact_detail(text)).filter(|d| !d.is_empty());
    event
}

pub(crate) fn record_guard_deny(root: &Path, hook: &str, code: Option<&str>, text: &str, session: Option<&str>) {
    if root.join(".bee").is_dir() {
        record(root, &guard_deny(&crate::hooks::adapter::now_iso(), hook, code, text, session));
    }
}

pub(crate) fn tool_failure(ts: &str, tool: &str, error: Option<&str>, session: Option<&str>) -> ErrorEvent {
    let code = match error {
        Some(text) if text.to_ascii_lowercase().contains("timed out") => "tool_timeout",
        Some(text) if text.to_ascii_lowercase().contains("interrupt") => "tool_interrupted",
        Some(text) if text.to_ascii_lowercase().contains("permission") => "tool_permission",
        Some(text) if text.to_ascii_lowercase().contains("exit code") => "tool_exit_code",
        _ => "tool_error",
    };
    let surface = if tool.is_empty() { UNCLASSIFIED } else { tool };
    let mut event = ErrorEvent::new(ts, Source::ToolFailure, code, surface);
    event.session = session.map(str::to_string);
    event.detail = error.map(redact_detail).filter(|d| !d.is_empty());
    event
}

pub(crate) fn record_tool_failure(root: &Path, tool: &str, error: Option<&str>, session: Option<&str>) {
    if !root.join(".bee").is_dir() {
        return;
    }
    record(root, &tool_failure(&crate::hooks::adapter::now_iso(), tool, error, session));
}

pub(crate) fn record_stop_block(root: &Path, kind: &str, session: Option<&str>) {
    if !root.join(".bee").is_dir() {
        return;
    }
    let mut event = ErrorEvent::new(&crate::hooks::adapter::now_iso(), Source::StopBlock, kind, "Stop");
    event.session = session.map(str::to_string);
    record(root, &event);
}

pub(crate) fn record_worker_status(
    root: &Path,
    status: &str,
    job: &str,
    cell: Option<&str>,
    feature: Option<&str>,
    role: Option<&str>,
) {
    let mut event = ErrorEvent::new(&crate::hooks::adapter::now_iso(), Source::WorkerStatus, status, "herding result");
    event.job = Some(job.to_string());
    event.cell = cell.map(str::to_string);
    event.feature = feature.map(str::to_string);
    event.role = role.map(str::to_string);
    record(root, &event);
}
