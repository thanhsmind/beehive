use super::record::{stamp, Record};
use super::reclaim::Actor;
use super::Store;
use serde_json::{json, Value};

pub(crate) fn append(store: &Store, record: Option<&Record>, actor: &Actor, action: &str, reason: &str, detail: Value) -> std::io::Result<()> {
    let mut row = json!({
        "time": stamp(record.map_or_else(chrono::Utc::now, Record::now)),
        "action": action,
        "reason": reason,
        "actor": actor.name(),
    });
    if let Some(record) = record {
        row["run_id"] = json!(record.run_id);
        row["feature"] = json!(record.feature.as_str());
        row["path"] = json!(record.dir().join(super::record::DATA).to_string_lossy());
        if record.test_clock {
            row["test_clock"] = json!(true);
        }
    }
    if let (Some(row), Value::Object(detail)) = (row.as_object_mut(), detail) {
        row.extend(detail);
    }
    Store::prepare(&store.main).map_err(|e| std::io::Error::other(e.message))?;
    crate::fsutil::append_jsonl(&store.audit_file(), &row)
}

pub(crate) fn rows(store: &Store) -> std::io::Result<Vec<Value>> {
    match std::fs::read_to_string(store.audit_file()) {
        Ok(text) => Ok(text.lines().map(|line| serde_json::from_str(line).unwrap_or_else(|_| json!({"unreadable_row": line}))).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}
