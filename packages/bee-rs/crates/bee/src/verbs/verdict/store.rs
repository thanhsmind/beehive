use super::fields as f;
use super::request::{CiBlock, Criterion, Request};
use crate::fsutil::append_jsonl;
use crate::lock::{acquire_store_lock, LockGuard, MAX_ATTEMPTS};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use std::path::Path;

pub fn read_rows(root: &Path, file: &str) -> Vec<Value> {
    let Ok(raw) = std::fs::read_to_string(root.join(".bee").join(file)) else { return Vec::new() };
    raw.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect()
}

pub const EVENT_FILE: &str = "verdict-events.jsonl";

pub fn readable(root: &Path, file: &str) -> Result<(), String> {
    let raw = match std::fs::read_to_string(root.join(".bee").join(file)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("cannot read .bee/{file}: {e}")),
    };
    match raw.lines().filter(|l| !l.trim().is_empty()).all(|l| serde_json::from_str::<Value>(l).is_ok()) {
        true => Ok(()),
        false => Err(format!(".bee/{file} holds a line that cannot be read")),
    }
}

pub fn lock_store(root: &Path) -> Result<LockGuard, String> {
    acquire_store_lock(root, "verdict-store", MAX_ATTEMPTS).map_err(|busy| busy.message())
}

pub fn events(root: &Path, request_id: &str, kind: &str) -> Vec<Value> {
    read_rows(root, EVENT_FILE)
        .into_iter()
        .filter(|r| r.get(f::REQUEST_ID).and_then(Value::as_str) == Some(request_id) && r.get(f::KIND).and_then(Value::as_str) == Some(kind))
        .collect()
}

pub fn append_event(root: &Path, kind: &str, mut row: Value) -> Result<u64, String> {
    let seq = read_rows(root, EVENT_FILE).iter().filter_map(|r| r.get(f::SEQ).and_then(Value::as_u64)).max().unwrap_or(0) + 1;
    row[f::SEQ] = json!(seq);
    row[f::KIND] = json!(kind);
    row[f::AT] = json!(Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    append_jsonl(&root.join(".bee").join(EVENT_FILE), &row).map_err(|e| format!("cannot append to .bee/{EVENT_FILE}: {e}"))?;
    Ok(seq)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lock {
    pub request_id: String,
    pub revision: u64,
    pub project: String,
    pub goal_id: Option<String>,
    pub task_id: Option<String>,
    pub expected_revision: Option<String>,
    pub criteria: Vec<Criterion>,
    pub ci: Option<CiBlock>,
}

fn opt(v: &Option<String>) -> Value {
    v.as_ref().map_or(Value::Null, |s| Value::String(s.clone()))
}

pub fn ci_json(ci: &Option<CiBlock>) -> Value {
    match ci {
        None => Value::Null,
        Some(c) => {
            let mut out = json!({(f::REQUIRED): c.required, (f::CHECKS): c.checks});
            if let Some(file) = &c.runs_file {
                out[f::RUNS_FILE] = Value::String(file.clone());
            }
            out
        }
    }
}

fn criteria_json(criteria: &[Criterion]) -> Vec<Value> {
    criteria
        .iter()
        .map(|c| json!({(f::CRITERION_ID): c.id, (f::TEXT): c.text, (f::REQUIRED): c.required, (f::SCOPE): c.scope, (f::EVIDENCE_KIND): c.evidence_kind}))
        .collect()
}

impl Lock {
    fn from_row(row: &Value) -> Option<Lock> {
        let text = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string);
        Some(Lock {
            request_id: text(f::REQUEST_ID)?,
            revision: row.get(f::REVISION)?.as_u64()?,
            project: text(f::PROJECT)?,
            goal_id: text(f::GOAL_ID),
            task_id: text(f::TASK_ID),
            expected_revision: text(f::EXPECTED_REVISION),
            criteria: super::request::parse_criteria(row).ok()?,
            ci: super::request::parse_ci(row).ok()?,
        })
    }

    pub fn to_json(&self, locked_at: &str) -> Value {
        json!({
            (f::SCHEMA): f::LOCK_SCHEMA,
            (f::REQUEST_ID): self.request_id,
            (f::REVISION): self.revision,
            (f::PROJECT): self.project,
            (f::GOAL_ID): opt(&self.goal_id),
            (f::TASK_ID): opt(&self.task_id),
            (f::EXPECTED_REVISION): opt(&self.expected_revision),
            (f::CRITERIA): criteria_json(&self.criteria),
            (f::CI): ci_json(&self.ci),
            (f::LOCKED_AT): locked_at,
        })
    }

    fn same_content(&self, other: &Lock) -> bool {
        self.project == other.project
            && self.goal_id == other.goal_id
            && self.task_id == other.task_id
            && self.expected_revision == other.expected_revision
            && self.criteria == other.criteria
            && self.ci == other.ci
    }
}

pub fn lock_of(req: &Request, revision: u64) -> Lock {
    Lock {
        request_id: req.request_id.clone(),
        revision,
        project: req.project.clone(),
        goal_id: req.goal_id.clone(),
        task_id: req.task_id.clone(),
        expected_revision: req.expected_revision.clone(),
        criteria: req.criteria.clone(),
        ci: req.ci.clone(),
    }
}

pub fn latest_lock(root: &Path, request_id: &str) -> Option<Lock> {
    read_rows(root, f::LOCK_FILE)
        .iter()
        .filter_map(Lock::from_row)
        .filter(|l| l.request_id == request_id)
        .max_by_key(|l| l.revision)
}

pub fn lock_criteria(root: &Path, req: &Request) -> Result<(Lock, bool), String> {
    let _guard = lock_store(root)?;
    let previous = latest_lock(root, &req.request_id);
    let next = lock_of(req, previous.as_ref().map_or(1, |p| p.revision + 1));
    if let Some(prev) = previous.filter(|p| p.same_content(&next)) {
        return Ok((prev, true));
    }
    let now = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    append_jsonl(&root.join(".bee").join(f::LOCK_FILE), &next.to_json(&now)).map_err(|e| format!("cannot append to .bee/{}: {e}", f::LOCK_FILE))?;
    Ok((next, false))
}

pub fn ci_lowered(lock: &Lock, req: &Request) -> bool {
    let Some(locked) = lock.ci.as_ref().filter(|c| c.required) else { return false };
    match &req.ci {
        Some(now) => !now.required || locked.checks.iter().any(|name| !now.checks.contains(name)),
        None => true,
    }
}

pub fn gate_reasons(lock: &Lock, req: &Request) -> Vec<&'static str> {
    let mut out = Vec::new();
    let same_revision = lock.expected_revision.as_deref().map(str::to_ascii_lowercase) == req.expected_revision.as_deref().map(str::to_ascii_lowercase);
    if lock.project != req.project || lock.goal_id != req.goal_id || lock.task_id != req.task_id || !same_revision {
        out.push(f::R_IDENTITY_MISMATCH);
    }
    let lowered = lock.criteria.iter().any(|locked| match req.criteria.iter().find(|c| c.id == locked.id) {
        None => true,
        Some(c) => (locked.required && !c.required) || locked.evidence_kind != c.evidence_kind,
    });
    if lowered {
        out.push(f::R_CRITERIA_CHANGED);
    }
    if ci_lowered(lock, req) {
        out.push(f::R_CI_REQUIREMENT_LOWERED);
    }
    out
}

pub fn find_duplicate(root: &Path, request_id: &str, event_id: &str) -> Option<Value> {
    read_rows(root, f::VERDICT_FILE)
        .into_iter()
        .find(|row| row.get(f::REQUEST_ID).and_then(Value::as_str) == Some(request_id) && row.get(f::EVENT_ID).and_then(Value::as_str) == Some(event_id))
        .and_then(|row| row.get(f::VERDICT).cloned())
}

fn issued(row: &Value) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(row.get(f::ISSUED_AT)?.as_str()?).ok().map(|d| d.with_timezone(&Utc))
}

pub fn is_late(root: &Path, req: &Request) -> bool {
    read_rows(root, f::VERDICT_FILE)
        .iter()
        .filter(|r| r.get(f::REQUEST_ID).and_then(Value::as_str) == Some(req.request_id.as_str()) && r.get(f::STALE).and_then(Value::as_bool) != Some(true))
        .filter_map(issued)
        .any(|at| at > req.issued_at)
}

pub fn append_verdict(root: &Path, req: &Request, stale: bool, verdict: &Value) -> Result<(), String> {
    let _guard = lock_store(root)?;
    push_verdict(root, req, stale, verdict)
}

pub fn push_verdict(root: &Path, req: &Request, stale: bool, verdict: &Value) -> Result<(), String> {
    let seq = read_rows(root, f::VERDICT_FILE).len() as u64 + 1;
    let row = json!({
        (f::REQUEST_ID): req.request_id,
        (f::EVENT_ID): req.event_id,
        (f::TASK_ID): opt(&req.task_id),
        (f::ISSUED_AT): req.issued_at_text,
        (f::SEQ): seq,
        (f::STALE): stale,
        (f::VERDICT): verdict,
    });
    append_jsonl(&root.join(".bee").join(f::VERDICT_FILE), &row).map_err(|e| format!("cannot append to .bee/{}: {e}", f::VERDICT_FILE))
}

pub fn newest(root: &Path, request_id: &str, task_id: Option<&str>) -> Option<Value> {
    read_rows(root, f::VERDICT_FILE)
        .into_iter()
        .filter(|r| r.get(f::REQUEST_ID).and_then(Value::as_str) == Some(request_id) && r.get(f::STALE).and_then(Value::as_bool) != Some(true))
        .filter(|r| task_id.is_none_or(|t| r.get(f::TASK_ID).and_then(Value::as_str).is_some_and(|x| x == t)))
        .max_by_key(|r| (issued(r), r.get(f::SEQ).and_then(Value::as_u64)))
        .and_then(|r| r.get(f::VERDICT).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::verdict::request::{parse, Parsed};

    fn req(task: &str, required: bool, extra: &str) -> Request {
        let raw = format!(
            r#"{{"schema":"bee-verify-request/1","request_id":"r","event_id":"e","project":"p","goal_id":"g","task_id":"{task}","profile":"code","expected_revision":"abc",
            "criteria":[{{"criterion_id":"a","required":{required},"evidence_kind":"ci"}}{extra}],"issued_at":"2026-12-18T10:00:00Z"}}"#
        );
        match parse(&raw) {
            Parsed::Request(r) => *r,
            other => panic!("{other:?}"),
        }
    }

    fn store() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".bee")).unwrap();
        dir
    }

    #[test]
    fn verdict_store_a_changed_lock_appends_revision_plus_one_and_keeps_the_old_row() {
        let dir = store();
        let (first, unchanged) = lock_criteria(dir.path(), &req("t", true, "")).unwrap();
        assert_eq!((first.revision, unchanged), (1, false));
        let (again, unchanged) = lock_criteria(dir.path(), &req("t", true, "")).unwrap();
        assert_eq!((again.revision, unchanged), (1, true));
        let (second, unchanged) = lock_criteria(dir.path(), &req("t", true, r#",{"criterion_id":"b"}"#)).unwrap();
        assert_eq!((second.revision, unchanged), (2, false));
        assert_eq!(read_rows(dir.path(), f::LOCK_FILE).len(), 2);
        assert_eq!(latest_lock(dir.path(), "r").unwrap().criteria.len(), 2);
        assert!(latest_lock(dir.path(), "other").is_none());
    }

    #[test]
    fn verdict_store_gate_names_task_swap_and_lowered_criteria() {
        let dir = store();
        let (lock, _) = lock_criteria(dir.path(), &req("t", true, "")).unwrap();
        assert!(gate_reasons(&lock, &req("t", true, "")).is_empty());
        assert_eq!(gate_reasons(&lock, &req("other", true, "")), vec![f::R_IDENTITY_MISMATCH]);
        let mut moved = req("t", true, "");
        moved.expected_revision = Some("def".into());
        assert_eq!(gate_reasons(&lock, &moved), vec![f::R_IDENTITY_MISMATCH]);
        assert_eq!(gate_reasons(&lock, &req("t", false, "")), vec![f::R_CRITERIA_CHANGED]);
        assert!(gate_reasons(&lock, &req("t", true, r#",{"criterion_id":"extra"}"#)).is_empty());
        let dropped = parse(r#"{"schema":"bee-verify-request/1","request_id":"r","event_id":"e","project":"p","goal_id":"g","task_id":"t","profile":"code","expected_revision":"abc","criteria":[],"issued_at":"2026-12-18T10:00:00Z"}"#);
        let Parsed::Request(dropped) = dropped else { panic!() };
        assert_eq!(gate_reasons(&lock, &dropped), vec![f::R_CRITERIA_CHANGED]);
    }

    #[test]
    fn verdict_store_duplicates_late_results_and_newest_lookup() {
        let dir = store();
        let r = req("t", true, "");
        assert!(find_duplicate(dir.path(), "r", "e").is_none());
        append_verdict(dir.path(), &r, false, &json!({"n": 1})).unwrap();
        assert_eq!(find_duplicate(dir.path(), "r", "e"), Some(json!({"n": 1})));
        assert!(find_duplicate(dir.path(), "r", "other").is_none());
        let mut older = req("t", true, "");
        older.issued_at -= chrono::Duration::hours(1);
        assert!(is_late(dir.path(), &older));
        assert!(!is_late(dir.path(), &r));
        append_verdict(dir.path(), &older, true, &json!({"n": 2})).unwrap();
        assert_eq!(newest(dir.path(), "r", None), Some(json!({"n": 1})));
        assert_eq!(newest(dir.path(), "r", Some("t")), Some(json!({"n": 1})));
        assert_eq!(newest(dir.path(), "r", Some("zzz")), None);
        assert_eq!(newest(dir.path(), "nope", None), None);
    }
}
