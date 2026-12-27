use super::model::{Mode, Op, Reason, Reply, BACKEND_NAME};
use super::paths::Root;
use serde_json::json;

#[derive(Default)]
pub(crate) struct Cost {
    pub(crate) started: bool,
    pub(crate) resident_mb: u64,
    pub(crate) groups: usize,
    pub(crate) shadowed: Option<Box<Reply>>,
}

pub(crate) fn append(root: &Root, reply: &Reply, cost: &Cost, bytes: usize) {
    let store = root.path().join(".bee");
    let plain = |p: &std::path::Path| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    if reply.mode == Mode::Off || reply.op == Op::Report || !plain(&store) {
        return;
    }
    let logs = store.join("logs");
    if logs.symlink_metadata().is_ok() && !plain(&logs) {
        return;
    }
    let seen = cost.shadowed.as_deref().unwrap_or(reply);
    let row = json!({
        "ts": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
        "session": crate::session_identity::env_session_id(),
        "op": reply.op.word(),
        "status": seen.state().word(),
        "reason": seen.reason().map(Reason::word),
        "backend": reply.backend.as_ref().map(|_| BACKEND_NAME),
        "mode": reply.mode.word(),
        "shadow": reply.mode == Mode::Shadow,
        "elapsed_ms": reply.elapsed_ms,
        "bytes": bytes,
        "groups": cost.groups,
        "truncated": seen.truncated(),
        "coverage": seen.coverage(),
        "started": cost.started,
        "rss_mb": cost.resident_mb,
    });
    let _ = crate::fsutil::append_jsonl(&logs.join("nav.jsonl"), &row);
}
