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

fn under_temp_dir(root: &Path) -> bool {
    let temp = std::env::temp_dir();
    let temp = temp.canonicalize().unwrap_or(temp);
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    root.starts_with(temp)
}

fn record_with_job(root: &Path, event: &ErrorEvent, env_job: Option<&str>) {
    if cfg!(test) && !under_temp_dir(root) {
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn rows(root: &Path) -> Vec<Value> {
        let raw = std::fs::read_to_string(root.join(".bee").join("logs").join("errors.jsonl")).unwrap_or_default();
        raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn errors_source_names_are_the_eight_kebab_sources() {
        let all = [
            Source::CliRefusal,
            Source::GuardDeny,
            Source::HookCrash,
            Source::ToolFailure,
            Source::WorkerStatus,
            Source::JobStall,
            Source::Detector,
            Source::StopBlock,
        ];
        let names: Vec<&str> = all.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            names,
            ["cli-refusal", "guard-deny", "hook-crash", "tool-failure", "worker-status", "job-stall", "detector", "stop-block"]
        );
        for s in all {
            assert_eq!(serde_json::to_value(s).unwrap(), Value::String(s.as_str().to_string()));
        }
    }

    #[test]
    fn errors_fingerprint_is_twelve_hex_of_the_nul_joined_triple() {
        let want = &crate::devtools::sha256_hex(b"cli-refusal\0needs_report\0cells finish")[..12];
        assert_eq!(fingerprint(Source::CliRefusal, "needs_report", "cells finish"), want);
        assert_eq!(want.len(), 12);
        assert!(want.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn errors_events_with_the_same_triple_share_a_fingerprint() {
        let a = ErrorEvent::new("t1", Source::CliRefusal, "x_y", "cells add");
        let b = ErrorEvent::new("t2", Source::CliRefusal, "x_y", "cells add");
        let c = ErrorEvent::new("t1", Source::CliRefusal, "x_y", "cells finish");
        let d = ErrorEvent::new("t1", Source::GuardDeny, "x_y", "cells add");
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_ne!(a.fingerprint, c.fingerprint);
        assert_ne!(a.fingerprint, d.fingerprint);
    }

    #[test]
    fn errors_detail_keeps_two_hundred_characters() {
        let long = "word ".repeat(100);
        assert_eq!(redact_detail(&long).chars().count(), 200);
        let wide = "é".repeat(300);
        assert_eq!(redact_detail(&wide).chars().count(), 200);
        assert_eq!(redact_detail("short  text\nhere"), "short text here");
    }

    #[test]
    fn errors_detail_replaces_a_secret_shaped_token() {
        let out = redact_detail("cell refused with AKIAIOSFODNN7EXAMPLE inside the text");
        assert_eq!(out, "cell refused with [redacted] inside the text");
        assert!(!out.contains("AKIA"));
    }

    #[test]
    fn errors_code_is_the_first_bracketed_snake_code() {
        assert_eq!(code_from_text("bee x: [stale_note] write the note. [other_code]", ""), "stale_note");
        assert_eq!(code_from_text("list [1] [bee] [Not_Snake] [real_one]", ""), "real_one");
        assert_eq!(code_from_text("[WORKTREE_MERGE_UNKNOWN_ID] no granted worktree", ""), "worktree_merge_unknown_id");
    }

    #[test]
    fn errors_code_is_a_slug_of_the_refused_clause_without_ids_numbers_quotes_or_paths() {
        let a = code_from_text("capCell: cell \"feb-1\" refused — needs a report with 3 proofs. More text.", "");
        let b = code_from_text("capCell: cell \"zzz-9\" refused — needs a report with 12 proofs. Other text.", "");
        assert_eq!(a, "needs_a_report_with_proofs");
        assert_eq!(a, b);
        let c = code_from_text("capCell: cell \"x\" refused — file src/a/b.rs is not in demo-1 scope", "");
        assert_eq!(c, "file_is_not_in_scope");
    }

    #[test]
    fn errors_code_slug_has_at_most_six_words() {
        let code = code_from_text("refused — one two three four five six seven eight", "");
        assert_eq!(code, "one_two_three_four_five_six");
    }

    #[test]
    fn errors_code_is_unclassified_when_nothing_matches() {
        assert_eq!(code_from_text("", ""), UNCLASSIFIED);
        assert_eq!(code_from_text("something failed", ""), "something_failed");
        assert_eq!(code_from_text("refused — 12 \"x\" /a/b", ""), UNCLASSIFIED);
    }

    #[test]
    fn errors_emitted_refusal_takes_its_reason_as_the_code() {
        let result = serde_json::json!({"ok": false, "type": "refused", "reason": "deploy_authorization_unknown", "fix": "use a UUID"});
        note_emitted_refusal(&result, "{ pretty json }");
        assert_eq!(take_refusal().as_deref(), Some("[deploy_authorization_unknown] use a UUID"));
        note_emitted_refusal(&serde_json::json!({"ok": false}), "plain text");
        assert_eq!(take_refusal().as_deref(), Some("plain text"));
    }

    #[test]
    fn errors_refusal_slot_is_taken_once() {
        assert_eq!(take_refusal(), None);
        note_refusal("first");
        note_refusal("second");
        assert_eq!(take_refusal().as_deref(), Some("second"));
        assert_eq!(take_refusal(), None);
    }

    #[test]
    fn errors_guard_code_prefers_a_screaming_code_then_a_bracket_then_the_guard_name() {
        assert_eq!(guard_code("bee worktree guard denied this write: WORKTREE_LINK_INVALID — x"), "worktree_link_invalid");
        assert_eq!(guard_code("bee x guard denied: [some_code] y"), "some_code");
        assert_eq!(guard_code("bee write guard denied this write: a.rs"), "write_guard");
        assert_eq!(guard_code("bee worker-guard denied this shell command: `git push`"), "worker_guard");
        assert_eq!(guard_code("???"), UNCLASSIFIED);
    }

    #[test]
    fn errors_tool_failure_code_is_a_class_of_the_error_string_and_detail_is_redacted() {
        let event = tool_failure("t", "Bash", Some("Command timed out with AKIAIOSFODNN7EXAMPLE"), Some("s"));
        assert_eq!(event.code, "tool_timeout");
        assert_eq!(event.surface, "Bash");
        assert_eq!(event.detail.as_deref(), Some("Command timed out with [redacted]"));
        let bare = tool_failure("t", "", None, None);
        assert_eq!(bare.code, "tool_error");
        assert_eq!(bare.detail, None);
    }

    #[test]
    fn errors_record_appends_one_bee_error_row_with_null_unknowns() {
        let tmp = tempfile::tempdir().unwrap();
        let mut event = ErrorEvent::new("2026-12-12T00:00:00.000Z", Source::CliRefusal, "needs_report", "cells finish");
        event.feature = Some("alpha".into());
        record_with_job(tmp.path(), &event, None);
        record_with_job(tmp.path(), &event, None);
        let got = rows(tmp.path());
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["schema"], "bee-error/1");
        assert_eq!(got[0]["source"], "cli-refusal");
        assert_eq!(got[0]["code"], "needs_report");
        assert_eq!(got[0]["surface"], "cells finish");
        assert_eq!(got[0]["feature"], "alpha");
        assert_eq!(got[0]["fingerprint"], event.fingerprint.as_str());
        for key in ["cell", "session", "role", "job", "detail"] {
            assert_eq!(got[0][key], Value::Null, "{key}");
        }
    }

    #[test]
    fn errors_record_in_a_test_build_writes_nothing_under_a_root_outside_temp_dir() {
        let outside = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let event = ErrorEvent::new("2026-12-13T00:00:00.000Z", Source::GuardDeny, "worker_guard", "worker_guard");
        record_with_job(outside.path(), &event, None);
        assert!(!outside.path().join(".bee").join("logs").join("errors.jsonl").exists());
    }

    #[test]
    fn errors_record_in_a_test_build_still_appends_under_a_temp_root() {
        let tmp = tempfile::tempdir().unwrap();
        let event = ErrorEvent::new("2026-12-13T00:00:00.000Z", Source::GuardDeny, "worker_guard", "worker_guard");
        record_with_job(tmp.path(), &event, None);
        assert_eq!(rows(tmp.path()).len(), 1);
    }

    #[test]
    fn errors_record_never_fails_the_caller_when_the_log_cannot_be_written() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee").join("logs"), "a file where the directory belongs").unwrap();
        let event = ErrorEvent::new("t", Source::CliRefusal, "x_y", "cells add");
        record(tmp.path(), &event);
        assert!(rows(tmp.path()).is_empty());
    }

    #[test]
    fn errors_cli_refusal_carries_code_surface_feature_session_and_redacted_detail() {
        let event = cli_refusal(
            "t",
            "cells add",
            Some("[no_files] refused with AKIAIOSFODNN7EXAMPLE"),
            Some("alpha".into()),
            Some("s-1".into()),
        );
        assert_eq!(event.code, "no_files");
        assert_eq!(event.surface, "cells add");
        assert_eq!(event.feature.as_deref(), Some("alpha"));
        assert_eq!(event.session.as_deref(), Some("s-1"));
        assert_eq!(event.detail.as_deref(), Some("[no_files] refused with [redacted]"));
        let bare = cli_refusal("t", "cells add", None, None, None);
        assert_eq!(bare.code, UNCLASSIFIED);
        assert_eq!(bare.detail, None);
    }

    struct Cwd {
        _lock: std::sync::MutexGuard<'static, ()>,
        orig: std::path::PathBuf,
    }

    impl Cwd {
        fn enter(target: &Path) -> Self {
            let lock = crate::verbs::drivers::TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let orig = std::env::current_dir().unwrap();
            std::env::set_current_dir(target).unwrap();
            Cwd { _lock: lock, orig }
        }
    }

    impl Drop for Cwd {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.orig);
        }
    }

    fn onboarded_repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        tmp
    }

    fn run_bee(root: &Path, argv: &[&str]) -> Option<std::process::ExitCode> {
        let _cwd = Cwd::enter(root);
        let args: Vec<std::ffi::OsString> = argv.iter().map(std::ffi::OsString::from).collect();
        let _ = take_refusal();
        crate::verbs::try_native(&args, std::time::Instant::now())
    }

    fn write_cell_file(root: &Path, name: &str, id: &str, verify: &str) -> String {
        let path = root.join(name);
        let cell = serde_json::json!({
            "id": id, "feature": "demo", "title": "t", "lane": "standard", "role": "docs", "action": "act",
            "files": ["docs/a.md"], "read_first": [], "must_haves": {"truths": ["ok"]},
            "verify": verify, "affects_skills": [], "affects_specs": []
        });
        std::fs::write(&path, cell.to_string()).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn last_row(root: &Path) -> Value {
        rows(root).pop().expect("an errors.jsonl row")
    }

    #[test]
    fn errors_cells_finish_refusal_writes_a_classified_cli_refusal_row() {
        let repo = onboarded_repo();
        let root = repo.path();
        let file = write_cell_file(root, "c.json", "demo-1", "true");
        assert_eq!(run_bee(root, &["cells", "add", "--file", &file]), Some(std::process::ExitCode::SUCCESS));
        assert!(rows(root).is_empty());
        assert_eq!(run_bee(root, &["cells", "finish", "--id", "demo-1"]), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["source"], "cli-refusal");
        assert_eq!(row["surface"], "cells finish");
        assert_eq!(row["code"], "report_is_required");
        assert_eq!(row["fingerprint"], fingerprint(Source::CliRefusal, "report_is_required", "cells finish").as_str());
    }

    #[test]
    fn errors_cells_add_refusal_writes_a_classified_cli_refusal_row() {
        let repo = onboarded_repo();
        let root = repo.path();
        let file = write_cell_file(root, "d.json", "demo-2", "none");
        assert_eq!(run_bee(root, &["cells", "add", "--file", &file]), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["surface"], "cells add");
        assert_eq!(row["code"], "this_repo_has_not_declared_itself");
        assert!(row["detail"].as_str().unwrap().chars().count() <= 200);
    }

    #[test]
    fn errors_state_gate_refusal_writes_a_classified_cli_refusal_row() {
        let repo = onboarded_repo();
        let root = repo.path();
        let argv = ["state", "gate", "--lane", "nope", "--name", "shape", "--approved", "true"];
        assert_eq!(run_bee(root, &argv), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["surface"], "state gate");
        assert_eq!(row["code"], "lane_does_not_exist_no");
    }

    #[test]
    fn errors_worktree_merge_refusal_keeps_its_bracketed_code() {
        let repo = onboarded_repo();
        let root = repo.path();
        assert_eq!(run_bee(root, &["worktree", "merge", "--id", "x"]), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["surface"], "worktree merge");
        assert_eq!(row["code"], "worktree_merge_unknown_id");
    }

    #[test]
    fn errors_dispatch_authorize_refusal_takes_the_reason_as_its_code() {
        let repo = onboarded_repo();
        let root = repo.path();
        let argv = ["dispatch", "authorize", "--id", "nope", "--release-version", "1.0.0", "--json"];
        assert_eq!(run_bee(root, &argv), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["surface"], "dispatch authorize");
        assert_eq!(row["code"], "deploy_authorization_unknown");
    }

    #[test]
    fn errors_refusal_without_a_pattern_is_unclassified_but_still_a_row() {
        let repo = onboarded_repo();
        let root = repo.path();
        assert_eq!(run_bee(root, &["cells", "add", "--file", "nope.json"]), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_ne!(row["code"], UNCLASSIFIED);
        assert_eq!(row["surface"], "cells add");
    }

    #[test]
    fn errors_failing_verb_with_no_noted_refusal_writes_an_unclassified_row() {
        let repo = onboarded_repo();
        let root = repo.path();
        let _ = take_refusal();
        crate::verbs::record_timing(root, "some verb", std::time::Instant::now(), false);
        let row = last_row(root);
        assert_eq!(row["source"], "cli-refusal");
        assert_eq!(row["surface"], "some verb");
        assert_eq!(row["code"], UNCLASSIFIED);
        assert_eq!(row["detail"], Value::Null);
    }

    #[test]
    fn errors_successful_verb_writes_no_row_and_clears_a_stale_note() {
        let repo = onboarded_repo();
        let root = repo.path();
        note_refusal("[stale_note] left over");
        crate::verbs::record_timing(root, "some verb", std::time::Instant::now(), true);
        assert!(rows(root).is_empty());
        assert_eq!(take_refusal(), None);
    }

    #[test]
    fn errors_timing_row_carries_code_and_session() {
        let repo = onboarded_repo();
        let root = repo.path();
        let file = write_cell_file(root, "c.json", "demo-1", "true");
        run_bee(root, &["cells", "add", "--file", &file]);
        run_bee(root, &["cells", "finish", "--id", "demo-1"]);
        let raw = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap();
        let timings: Vec<Value> = raw.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let ok_row = timings.iter().find(|r| r["cmd"] == "cells add").unwrap();
        assert_eq!(ok_row["ok"], true);
        assert_eq!(ok_row["code"], Value::Null);
        assert!(ok_row.get("session").is_some());
        let refused = timings.iter().find(|r| r["cmd"] == "cells finish").unwrap();
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["code"], "report_is_required");
        assert!(refused.get("session").is_some());
    }

    fn git_ok(dir: &Path, args: &[&str]) {
        let status = std::process::Command::new("git").current_dir(dir).args(args).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn granted_worktree(tmp: &Path) -> std::path::PathBuf {
        let tmp = dunce::canonicalize(tmp).unwrap();
        let main = tmp.join("main");
        std::fs::create_dir_all(main.join(".bee").join("runtime")).unwrap();
        std::fs::write(main.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        std::fs::write(main.join("f.txt"), "x").unwrap();
        git_ok(&main, &["init", "-q", "-b", "main", "."]);
        git_ok(&main, &["config", "user.email", "a@b.c"]);
        git_ok(&main, &["config", "user.name", "t"]);
        git_ok(&main, &["add", "-A"]);
        git_ok(&main, &["commit", "-qm", "init"]);
        let granted = tmp.join("wt-granted");
        git_ok(&main, &["worktree", "add", "-q", granted.to_str().unwrap(), "-b", "wt/g"]);
        std::fs::write(main.join(".bee").join("runtime").join("worktree-grants.json"), "{\"wt-granted\": true}\n").unwrap();
        std::fs::create_dir_all(granted.join(".bee").join("runtime")).unwrap();
        std::fs::write(granted.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        std::fs::write(
            granted.join(".bee").join("runtime").join("worktree-identity.json"),
            "{\"feature\":\"lane-feat\"}",
        )
        .unwrap();
        granted
    }

    #[test]
    fn errors_feature_resolves_from_the_granted_worktree_lane_when_no_session_is_bound() {
        let tmp = tempfile::tempdir().unwrap();
        let granted = granted_worktree(tmp.path());
        let nested = granted.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let row = crate::verbs::timing_row(&granted, "x y", 1, true, "t", None, None, &nested);
        assert_eq!(row["feature"], "lane-feat");
        let plain = onboarded_repo();
        let none = crate::verbs::timing_row(plain.path(), "x y", 1, true, "t", None, None, plain.path());
        assert_eq!(none["feature"], Value::Null);

        let _cwd = Cwd::enter(&nested);
        let _ = take_refusal();
        crate::verbs::record_timing(&granted, "x y", std::time::Instant::now(), false);
        drop(_cwd);
        assert_eq!(last_row(&granted)["feature"], "lane-feat");
    }

    #[test]
    fn errors_refusal_code_ignores_the_id_the_path_and_the_number_it_carries() {
        let a = code_from_text("capCell: cell \"feb-1\" refused — file src/a/b.rs is not in scope of 3 files. Fix it.", "");
        let b = code_from_text("capCell: cell \"zz-42\" refused — file docs/x/y.md is not in scope of 17 files. Other.", "");
        let c = code_from_text("capCell: cell `q-7` refused — file /tmp/q.txt is not in scope of 120 files", "");
        assert_eq!(a, "file_is_not_in_scope_of");
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_ne!(a, UNCLASSIFIED);
    }

    #[test]
    fn errors_akia_token_in_a_refusal_never_reaches_the_ledger_file() {
        let repo = onboarded_repo();
        let root = repo.path();
        let _cwd = Cwd::enter(root);
        let _ = take_refusal();
        note_refusal("capCell: cell \"x-1\" refused — key AKIAIOSFODNN7EXAMPLE leaked in report");
        crate::verbs::record_timing(root, "cells finish", std::time::Instant::now(), false);
        record_guard_deny(root, "write-guard", None, "bee write guard denied this write: AKIAIOSFODNN7EXAMPLE", None);
        record_tool_failure(root, "Bash", Some("exit code 1 AKIAIOSFODNN7EXAMPLE"), None);
        drop(_cwd);
        let raw = std::fs::read_to_string(root.join(".bee").join("logs").join("errors.jsonl")).unwrap();
        assert_eq!(raw.lines().count(), 3);
        assert!(!raw.contains("AKIA"), "{raw}");
        assert!(raw.contains("[redacted]"));
        let timings = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap_or_default();
        assert!(!timings.contains("AKIA"), "{timings}");
    }

    #[test]
    fn errors_refused_cells_add_in_a_granted_worktree_writes_a_classified_row_with_the_lane_feature() {
        let tmp = tempfile::tempdir().unwrap();
        let granted = granted_worktree(tmp.path());
        let file = write_cell_file(&granted, "d.json", "demo-3", "none");
        assert_eq!(run_bee(&granted, &["cells", "add", "--file", &file]), Some(std::process::ExitCode::FAILURE));
        let main = granted.parent().unwrap().join("main");
        let ledger: Vec<Value> = rows(&granted).into_iter().chain(rows(&main)).collect();
        let row = ledger.last().expect("a cli-refusal row");
        assert_eq!(row["source"], "cli-refusal");
        assert_eq!(row["surface"], "cells add");
        assert_eq!(row["code"], "this_repo_has_not_declared_itself");
        assert_eq!(row["feature"], "lane-feat");
    }

    #[test]
    fn errors_code_takes_the_reason_after_a_surface_label_and_keeps_multi_word_leads() {
        let text = "cells finish: --report key \"deviations\" must be an array.";
        assert_eq!(code_from_text(text, "cells finish"), "key_must_be_an_array");
        assert_eq!(code_from_text("capCell: file is outside scope", "cells finish"), "file_is_outside_scope");
        assert_eq!(code_from_text("bee blind check: dossier is unreadable", "blind check"), "dossier_is_unreadable");
        assert_eq!(
            code_from_text("missing required flag(s): --approved", "gate approve"),
            "missing_required"
        );
        assert_eq!(code_from_text("something failed", "x"), "something_failed");
    }

    #[test]
    fn errors_code_never_holds_a_dashed_token_and_keeps_rule_one_and_two_codes() {
        let code = code_from_text("cells finish: feature error-ledger-coverage has no cell", "cells finish");
        assert_eq!(code, "feature_has_no_cell");
        assert!(!code.contains('-'));
        assert_eq!(code_from_text("x: [stale_note] write it", "x"), "stale_note");
        assert_eq!(code_from_text("refused — 12 \"x\" /a/b", "x"), UNCLASSIFIED);
        assert_eq!(code_from_text("--- ::: 12", "x"), UNCLASSIFIED);
    }

    #[test]
    fn errors_timing_row_and_refusal_row_share_the_session_and_the_code() {
        let repo = onboarded_repo();
        let root = repo.path();
        let _ = take_refusal();
        note_refusal("cells finish: --report key \"deviations\" must be an array.");
        crate::verbs::record_timing_for(
            root,
            "cells finish",
            std::time::Instant::now(),
            false,
            Some("sess-claude-1".to_string()),
        );
        let row = last_row(root);
        assert_eq!(row["session"], "sess-claude-1");
        assert_eq!(row["code"], "key_must_be_an_array");
        let raw = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap();
        let timing: Value = serde_json::from_str(raw.lines().last().unwrap()).unwrap();
        assert_eq!(timing["session"], "sess-claude-1");
        assert_eq!(timing["code"], row["code"]);
    }

    #[test]
    fn errors_refused_blind_check_and_backlog_add_write_a_row_with_a_detail() {
        let repo = onboarded_repo();
        let root = repo.path();
        assert_eq!(
            run_bee(root, &["blind", "check", "--dossier", "nope.md", "--json"]),
            Some(std::process::ExitCode::FAILURE)
        );
        let blind = last_row(root);
        assert_eq!(blind["surface"], "blind check");
        assert_eq!(blind["code"], "dossier_unreadable");
        assert!(blind["detail"].as_str().is_some_and(|d| !d.is_empty()), "{blind}");
        assert_eq!(run_bee(root, &["backlog", "add"]), Some(std::process::ExitCode::FAILURE));
        let backlog = last_row(root);
        assert_eq!(backlog["surface"], "backlog add");
        assert_ne!(backlog["code"], UNCLASSIFIED);
        assert!(backlog["detail"].as_str().is_some_and(|d| !d.is_empty()), "{backlog}");
    }

    #[test]
    fn errors_refused_knowledge_check_writes_a_row_with_a_detail() {
        let repo = onboarded_repo();
        let root = repo.path();
        let dir = root.join("docs").join("knowledge").join("areas").join("a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("bad.md"), "no frontmatter at all\n").unwrap();
        assert_eq!(run_bee(root, &["knowledge", "check"]), Some(std::process::ExitCode::FAILURE));
        let row = last_row(root);
        assert_eq!(row["surface"], "knowledge check");
        assert!(row["detail"].as_str().is_some_and(|d| !d.is_empty()), "{row}");
    }

    #[test]
    fn errors_claude_code_session_lands_on_the_timing_row_and_the_refusal_row() {
        let claude_only = crate::session_identity::resolve_env_session_id_from(|k| match k {
            "CLAUDE_CODE_SESSION_ID" => Some("claude-sess-7".into()),
            _ => None,
        });
        assert_eq!(claude_only.as_deref(), Some("claude-sess-7"));
        let both = crate::session_identity::resolve_env_session_id_from(|k| match k {
            "BEE_SESSION_ID" => Some("bee-sess-7".into()),
            "CLAUDE_CODE_SESSION_ID" => Some("claude-sess-7".into()),
            _ => None,
        });
        assert_eq!(both.as_deref(), Some("bee-sess-7"));
        let repo = onboarded_repo();
        let root = repo.path();
        let _cwd = Cwd::enter(root);
        let _ = take_refusal();
        note_refusal("capCell: lane \"small\" cell \"x\" requires non-empty files_changed");
        crate::verbs::record_timing_for(root, "cells finish", std::time::Instant::now(), false, claude_only);
        drop(_cwd);
        let row = last_row(root);
        assert_eq!(row["source"], "cli-refusal");
        assert_eq!(row["session"], "claude-sess-7");
        assert_eq!(row["code"], "lane_cell_requires");
        let raw = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap();
        let timing: Value = serde_json::from_str(raw.lines().last().unwrap()).unwrap();
        assert_eq!(timing["session"], "claude-sess-7");
        assert_eq!(timing["code"], row["code"]);
    }

    #[test]
    fn errors_bound_session_feature_wins_over_the_worktree_lane_feature() {
        let tmp = tempfile::tempdir().unwrap();
        let granted = granted_worktree(tmp.path());
        let nested = granted.join("sub");
        std::fs::create_dir_all(&nested).unwrap();
        let sessions = granted.join(".bee").join("sessions");
        std::fs::create_dir_all(&sessions).unwrap();
        std::fs::write(sessions.join("sess-a.json"), "{\"id\":\"sess-a\",\"lane\":\"feat-a\"}\n").unwrap();
        let _cwd = Cwd::enter(&nested);
        let _ = take_refusal();
        note_refusal("cells finish: --report key \"deviations\" must be an array.");
        crate::verbs::record_timing_for(&granted, "cells finish", std::time::Instant::now(), false, Some("sess-a".into()));
        drop(_cwd);
        let row = last_row(&granted);
        assert_eq!(row["session"], "sess-a");
        assert_eq!(row["feature"], "feat-a");
        let raw = std::fs::read_to_string(granted.join(".bee").join("logs").join("timings.jsonl")).unwrap();
        let timing: Value = serde_json::from_str(raw.lines().last().unwrap()).unwrap();
        assert_eq!(timing["feature"], "feat-a");
    }

    #[test]
    fn errors_third_rule_classifies_real_refusal_texts() {
        assert_eq!(
            code_from_text("cells finish: --report key \"deviations\" must be an array.", "cells finish"),
            "key_must_be_an_array"
        );
        assert_eq!(
            code_from_text(
                "missing required flag(s): --approved. Example: bee gate approve --gate x --approved true",
                "gate approve"
            ),
            "missing_required"
        );
        assert_eq!(
            code_from_text("capCell: lane \"small\" cell \"x\" requires non-empty files_changed", "cells finish"),
            "lane_cell_requires"
        );
        assert_eq!(code_from_text("Something Failed Badly", "x y"), "something_failed_badly");
    }

    #[test]
    fn errors_third_rule_never_overrides_rule_one_or_two_and_leaves_empty_text_unclassified() {
        assert_eq!(code_from_text("cells finish: [no_report] write a report", "cells finish"), "no_report");
        assert_eq!(
            code_from_text("capCell: cell \"feb-1\" refused — needs a report with 3 proofs. More.", "cells finish"),
            "needs_a_report_with_proofs"
        );
        for text in ["", "   ", "--- ::: 12", "cells finish: ", "cells finish: 42 \"x\" /a/b.rs", "x: --flag"] {
            assert_eq!(code_from_text(text, "cells finish"), UNCLASSIFIED, "{text:?}");
        }
    }

    #[test]
    fn errors_third_rule_code_never_holds_a_dashed_slug() {
        let texts = [
            "cells finish: cell elc-3 has no claim for error-ledger-coverage",
            "feature error-ledger-coverage is not approved",
            "bee cells finish: worker w-elc-3 lost its lease",
            "capCell: lane small-lane requires non-empty files_changed",
        ];
        for text in texts {
            let code = code_from_text(text, "cells finish");
            assert_ne!(code, UNCLASSIFIED, "{text:?}");
            assert!(!code.contains('-'), "{text:?} -> {code}");
            for slug in ["elc", "error_ledger", "ledger_coverage", "small_lane", "non_empty", "w_elc"] {
                assert!(!code.contains(slug), "{text:?} -> {code}");
            }
        }
    }

    #[test]
    fn errors_record_fills_a_missing_job_from_the_herding_job_id() {
        let tmp = tempfile::tempdir().unwrap();
        let event = ErrorEvent::new("2026-12-13T00:00:00.000Z", Source::GuardDeny, "x_y", "Bash");
        record_with_job(tmp.path(), &event, Some("job-42"));
        assert_eq!(rows(tmp.path())[0]["job"], "job-42");
    }

    #[test]
    fn errors_record_leaves_the_job_null_without_the_herding_job_id() {
        let tmp = tempfile::tempdir().unwrap();
        let event = ErrorEvent::new("2026-12-13T00:00:00.000Z", Source::GuardDeny, "x_y", "Bash");
        record_with_job(tmp.path(), &event, None);
        record_with_job(tmp.path(), &event, Some(""));
        assert!(rows(tmp.path()).iter().all(|r| r["job"].is_null()));
    }

    #[test]
    fn errors_record_keeps_a_job_the_row_already_has() {
        let tmp = tempfile::tempdir().unwrap();
        let mut event = ErrorEvent::new("2026-12-13T00:00:00.000Z", Source::WorkerStatus, "x_y", "herding result");
        event.job = Some("job-own".to_string());
        record_with_job(tmp.path(), &event, Some("job-env"));
        assert_eq!(rows(tmp.path())[0]["job"], "job-own");
    }
}
