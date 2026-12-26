// integration_queue — native port of packages/bee/lib/integration-queue.mjs
// (multisession-native-22: the durable merge queue + the processor lease that
// `bee worktree merge` drains through).
//
// LIBRARY module (no `try_native`, no probe line in verbs/mod.rs) — the same
// shape lease_store.rs and verbs/workflow_store.rs have. Its ONE consumer is
// verbs/worktree.rs's `worktree merge` (advisor condition A: no other CLI verb
// is queue-aware), which is why this file exists at all.
//
// Provenance, function by function (integration-queue.mjs → this file):
//   integrationQueueDir          → queue_dir
//   queueRecordPath              → queue_record_path
//   listQueueRecords             → list_queue_records
//   nextQueueSeq                 → next_queue_seq
//   enqueueMergeRequest          → enqueue_merge_request
//   writeQueueStatus             → write_queue_status
//   queueStatusFor / queuePosition → queue_status_for / queue_position
//   frontOfLine                  → front_of_line
//   readProcessorLeaseRaw        → read_processor_lease_raw
//   tryBecomeProcessor           → try_become_processor
//   renewProcessorLease          → renew_processor_lease
//   releaseProcessorLease        → release_processor_lease
//   checkProcessorLeaseEpoch     → check_processor_lease_epoch
//   runThroughQueue              → run_through_queue
//   processAsOwner               → process_as_owner
//
// Locking: identical lock-name strings to Node — `integration-queue` on
// `controlRoot` for every enqueue/status write (never held across a merge),
// and lease_store.rs's own `lease:<sha256(file)>` for the processor record. So
// the two runtimes serialize against each other mid-campaign (contract C1).
//
// DELEGATION POSTURE. `run_through_queue` is reached only AFTER
// verbs/worktree.rs has taken the `integration-queue` lock, so nothing in here
// may return "delegate" for an ordinary shape — campaign rule 2 (a delegation
// after a lock acquire doubles lock.rs's contention.jsonl row, which is real
// `.bee/` state, not just telemetry). Everything that COULD have delegated is
// therefore pre-checked by the caller before the first acquire:
//   * a corrupt queue record — `readJson(file, null)` warns with a V8 message
//     in Node, so `preflight_queue_readable` classifies the whole directory up
//     front (verbs/worktree.rs calls it before any lock).
//   * a corrupt/exotic processor-lease record — lease-store's `readLeaseSafe`
//     never warns (it returns null), so a corrupt record is genuinely silent
//     in both runtimes and needs no probe.
// The one accepted residual, identical in kind to verbs/workspace_store.rs's:
// an fs WRITE that fails inside the hold still delegates late. Every step
// taken by then is idempotent (a failed enqueue wrote no record, so the Node
// re-run picks the same seq back up), so the re-run reproduces the same store
// — the cost is one extra contention.jsonl "acquired" row, the same cost that
// module already documents.

#![allow(dead_code)]

use crate::fsutil::{ensure_dir, read_json, write_json_atomic, ReadJson};
use crate::lease_store::{self, LeaseErr, LR};
use crate::lock;
use crate::verbs::reservations::{date_parse_val, jget, js_numberify, now_iso, now_ms, truthy};
use serde_json::{json, Map, Value};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;

static OWNER_FOR_CHILDREN: Mutex<Option<File>> = Mutex::new(None);

const QUEUE_LOCK_NAME: &str = "integration-queue";
const PROCESSOR_RESOURCE_ID: &str = "integration-processor";
/// descriptive only — see the .mjs module header, C4.
const PROCESSOR_WORKFLOW_ID: &str = "integration-queue";
const SEQ_WIDTH: usize = 6;
const QUEUE_LOCK_ATTEMPTS: u32 = 700;
const OWNER_LOCK_FIELD: &str = "owner_lock";
const UNOWNED_RECORD_ABANDONED_AFTER_MS: f64 = 3_600_000.0;

pub(crate) const DEFAULT_PROCESSOR_TTL_SECONDS: f64 = 120.0;
pub(crate) const DEFAULT_RENEW_INTERVAL_MS: f64 = 30_000.0;
/// "a few minutes" (advisor condition B).
pub(crate) const DEFAULT_WAIT_BOUND_MS: f64 = 180_000.0;
pub(crate) const DEFAULT_POLL_INTERVAL_MS: f64 = 500.0;

/// The failure channel this module hands back to verbs/worktree.rs. `Ex` is
/// the "Node would print V8/libuv bytes here" case; see the module header for
/// why it can only ever arise from a write failure once the caller has locked.
#[derive(Debug)]
pub(crate) enum QErr {
    /// lock.mjs LockBusyError — deterministic bytes, reproduced natively.
    LockBusy(String),
    /// A typed IntegrationQueueError / LeaseStoreError message.
    Msg(String),
    /// Delegate.
    Ex,
}

impl From<LeaseErr> for QErr {
    fn from(e: LeaseErr) -> Self {
        match e {
            LeaseErr::Refused(r) => QErr::Msg(r.message),
            LeaseErr::LockBusy(b) => QErr::LockBusy(b.message()),
            LeaseErr::Exotic => QErr::Ex,
        }
    }
}

pub(crate) type QR<T> = Result<T, QErr>;

// ─── queue directory / records ─────────────────────────────────────────────

pub(crate) fn queue_dir(control_root: &Path) -> PathBuf {
    control_root
        .join(".bee")
        .join("runtime")
        .join("integration")
        .join("queue")
}

fn queue_record_path(control_root: &Path, seq: f64) -> PathBuf {
    // `String(seq).padStart(6, '0')` — seq is always a small positive integer
    // here (nextQueueSeq derives it from parsed filenames).
    let n = seq as i64;
    queue_dir(control_root).join(format!("{:0width$}.json", n, width = SEQ_WIDTH))
}

/// A queue record plus the `seq` spread in over whatever the file carried.
#[derive(Clone, Debug)]
pub(crate) struct QueueRecord {
    pub seq: f64,
    pub value: Map<String, Value>,
}

impl QueueRecord {
    fn status(&self) -> Option<&str> {
        match self.value.get("status") {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    fn is_open(&self) -> bool {
        matches!(self.status(), Some("queued") | Some("processing"))
    }

    fn has_owner_lock(&self) -> bool {
        self.value.get(OWNER_LOCK_FIELD) == Some(&Value::Bool(true))
    }

    fn open_since_ms(&self) -> Option<f64> {
        let at = self.value.get("processing_started_at").or_else(|| self.value.get("requested_at"));
        date_parse_val(at).ok().flatten()
    }
}

/// `Number.parseInt(name.slice(0, -'.json'.length), 10)` — leading digits win,
/// trailing junk is ignored, a non-numeric prefix is NaN (dropped by the
/// `Number.isFinite` guard).
fn js_parse_int(s: &str) -> Option<f64> {
    let t = s.trim_start_matches([' ', '\t', '\n', '\r', '\u{0b}', '\u{0c}', '\u{a0}']);
    let (neg, t) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let v: f64 = digits.parse().ok()?;
    Some(if neg { -v } else { v })
}

/// integration-queue.mjs listQueueRecords. A record file that does not parse
/// makes `readJson` warn with a V8 message in Node — `preflight_queue_readable`
/// (below) is what keeps that shape from ever reaching here.
fn list_queue_records(control_root: &Path) -> QR<Vec<QueueRecord>> {
    let Ok(entries) = std::fs::read_dir(queue_dir(control_root)) else {
        return Ok(Vec::new()); // directory not created yet
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries.flatten() {
        match entry.file_name().to_str() {
            Some(n) => names.push(n.to_string()),
            None => return Err(QErr::Ex), // a non-UTF-8 name Node would still read
        }
    }
    let mut records: Vec<QueueRecord> = Vec::new();
    for name in names {
        if !name.ends_with(".json") {
            continue;
        }
        let Some(seq) = js_parse_int(&name[..name.len() - ".json".len()]) else {
            continue; // Number.isFinite(NaN) === false
        };
        if !seq.is_finite() {
            continue;
        }
        let parsed = match read_json(&queue_dir(control_root).join(&name)) {
            ReadJson::Missing => continue,              // readJson -> null -> skipped
            ReadJson::Corrupt => return Err(QErr::Ex),  // V8-worded warn in Node
            ReadJson::Parsed(v) => js_numberify(&v).map_err(|_| QErr::Ex)?,
        };
        // `if (record)` — a falsy parse (null/false/0/"") is skipped.
        if !truthy(&parsed) {
            continue;
        }
        // `{ ...record, seq }` — a non-object spreads to nothing but `seq`.
        let mut value = match parsed {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        value.insert("seq".into(), json!(seq));
        records.push(QueueRecord { seq, value });
    }
    // `records.sort((a, b) => a.seq - b.seq)` — a numeric comparator; the
    // seqs are all finite here, so a total order exists.
    records.sort_by(|a, b| a.seq.partial_cmp(&b.seq).unwrap_or(std::cmp::Ordering::Equal));
    Ok(records)
}

/// The caller-side probe (see the module header): classify every queue record
/// BEFORE the first lock, so a corrupt one delegates with zero bytes emitted
/// and zero locks taken.
pub(crate) fn preflight_queue_readable(control_root: &Path) -> bool {
    list_queue_records(control_root).is_ok()
}

/// nextQueueSeq — highest existing seq + 1 (1 when empty). Only ever called
/// from inside the `integration-queue` hold.
fn next_queue_seq(control_root: &Path) -> QR<f64> {
    let records = list_queue_records(control_root)?;
    Ok(match records.last() {
        None => 1.0,
        Some(last) => last.seq + 1.0,
    })
}

fn lock_queue(control_root: &Path) -> QR<lock::LockGuard> {
    lock::acquire_store_lock(control_root, QUEUE_LOCK_NAME, QUEUE_LOCK_ATTEMPTS)
        .map_err(|b| QErr::LockBusy(b.message()))
}

fn owner_lock_path(control_root: &Path, seq: f64) -> PathBuf {
    queue_record_path(control_root, seq).with_extension("lock")
}

fn claim_owner_lock(path: &Path) -> QR<Option<File>> {
    let failed = |e: std::io::Error| QErr::Msg(format!("cannot lock {}: {e}", path.display()));
    let file = File::options().write(true).create(true).truncate(false).open(path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(failed(e)),
    }
}

enum Owner {
    Living,
    Gone(Option<File>),
}

fn owner_of(control_root: &Path, record: &QueueRecord, now: f64) -> Owner {
    if record.has_owner_lock() {
        match File::options().write(true).open(owner_lock_path(control_root, record.seq)) {
            Ok(file) => {
                return match file.try_lock() {
                    Ok(()) => Owner::Gone(Some(file)),
                    Err(_) => Owner::Living,
                };
            }
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Owner::Living,
            Err(_) => {}
        }
    }
    match record.open_since_ms() {
        Some(since) if now - since > UNOWNED_RECORD_ABANDONED_AFTER_MS => Owner::Gone(None),
        _ => Owner::Living,
    }
}

pub(crate) fn child_stdin() -> Stdio {
    let held = OWNER_FOR_CHILDREN.lock().ok().and_then(|owner| owner.as_ref().and_then(|file| file.try_clone().ok()));
    held.map_or_else(Stdio::null, Stdio::from)
}

pub(crate) fn request_is_gone(control_root: &Path, seq: f64) -> bool {
    let records = list_queue_records(control_root).unwrap_or_default();
    records.iter().any(|record| record.seq == seq && matches!(owner_of(control_root, record, now_ms()), Owner::Gone(Some(_))))
}

fn take_the_lease_of_the_dead(control_root: &Path) {
    let Some(lease) = read_processor_lease_raw(control_root) else { return };
    let holder = jget(&lease, "workspace_id").and_then(Value::as_str).and_then(|id| id.rsplit_once('#')).and_then(|(_, seq)| seq.parse::<f64>().ok());
    if holder.is_some_and(|seq| request_is_gone(control_root, seq)) {
        release_processor_lease(control_root, jget(&lease, "epoch").unwrap_or(&Value::Null));
    }
}

fn abandon_dead_requests(control_root: &Path, own_seq: f64) -> QR<()> {
    for record in list_queue_records(control_root)? {
        if record.seq == own_seq || !record.is_open() {
            continue;
        }
        let Owner::Gone(held) = owner_of(control_root, &record, now_ms()) else {
            continue;
        };
        write_queue_status(
            control_root,
            record.seq,
            "abandoned",
            &[("finished_at", Value::String(now_iso()))],
        )?;
        drop(held);
    }
    Ok(())
}

/// enqueueMergeRequest — one durable record, appended under
/// `withStoreLock(controlRoot, 'integration-queue')`.
pub(crate) fn enqueue_merge_request(
    control_root: &Path,
    worktree_id: &str,
    requested_by_session: &str,
    now: &str,
) -> QR<(QueueRecord, File)> {
    let id = worktree_id.trim();
    if id.is_empty() {
        return Err(QErr::Msg(
            "enqueueMergeRequest: worktreeId is required.".to_string(),
        ));
    }
    let session = requested_by_session.trim();
    if session.is_empty() {
        return Err(QErr::Msg(
            "enqueueMergeRequest: requestedBySession is required.".to_string(),
        ));
    }
    let mut guard = lock_queue(control_root)?;
    let out = (|| -> QR<(QueueRecord, File)> {
        ensure_dir(&queue_dir(control_root)).map_err(|_| QErr::Ex)?;
        let mut seq = next_queue_seq(control_root)?;
        let owner = loop {
            if let Some(file) = claim_owner_lock(&owner_lock_path(control_root, seq))? {
                break file;
            }
            seq += 1.0;
        };
        let mut record = Map::new();
        record.insert("seq".into(), json!(seq));
        record.insert("worktree_id".into(), Value::String(id.to_string()));
        record.insert("feature".into(), Value::Null); // bee.mjs always passes null
        record.insert(
            "requested_by_session".into(),
            Value::String(session.to_string()),
        );
        record.insert("requested_at".into(), Value::String(now.to_string()));
        record.insert("status".into(), json!("queued"));
        record.insert(OWNER_LOCK_FIELD.into(), Value::Bool(true));
        write_json_atomic(
            &queue_record_path(control_root, seq),
            &Value::Object(record.clone()),
        )
        .map_err(|_| QErr::Ex)?;
        Ok((QueueRecord { seq, value: record }, owner))
    })();
    guard.release();
    out
}

/// writeQueueStatus — `{...current, status, ...extra}` under the queue lock.
/// A pruned record is a no-op (Node returns null).
fn write_queue_status(
    control_root: &Path,
    seq: f64,
    status: &str,
    extra: &[(&str, Value)],
) -> QR<()> {
    let mut guard = lock_queue(control_root)?;
    let out = (|| -> QR<()> {
        let file = queue_record_path(control_root, seq);
        let current = match read_json(&file) {
            ReadJson::Missing => return Ok(()), // record pruned/gone
            ReadJson::Corrupt => return Err(QErr::Ex),
            ReadJson::Parsed(v) => js_numberify(&v).map_err(|_| QErr::Ex)?,
        };
        let mut next = match current {
            Value::Object(m) => m,
            Value::Null | Value::Bool(false) => return Ok(()), // `if (!current) return null`
            _ => Map::new(),
        };
        if !matches!(next.get("status").and_then(Value::as_str), Some("queued") | Some("processing")) {
            return Ok(());
        }
        // JS spread: an existing key keeps its ORIGINAL position.
        next.insert("status".into(), Value::String(status.to_string()));
        for (k, v) in extra {
            next.insert((*k).to_string(), v.clone());
        }
        write_json_atomic(&file, &Value::Object(next)).map_err(|_| QErr::Ex)?;
        Ok(())
    })();
    guard.release();
    out
}

/// queueStatusFor(controlRoot, seq)?.status ?? 'queued'.
fn queue_status_for(control_root: &Path, seq: f64) -> QR<Option<String>> {
    match read_json(&queue_record_path(control_root, seq)) {
        ReadJson::Missing => Ok(None),
        ReadJson::Corrupt => Err(QErr::Ex),
        ReadJson::Parsed(v) => Ok(match jget(&v, "status") {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        }),
    }
}

/// queuePosition — 1-based position among every still-OPEN record.
struct Position {
    position: usize,
    ahead: usize,
    total_open: usize,
}

fn queue_position(control_root: &Path, seq: f64) -> QR<Option<Position>> {
    let open: Vec<QueueRecord> = list_queue_records(control_root)?
        .into_iter()
        .filter(QueueRecord::is_open)
        .collect();
    let Some(idx) = open.iter().position(|r| r.seq == seq) else {
        return Ok(None);
    };
    Ok(Some(Position {
        position: idx + 1,
        ahead: idx,
        total_open: open.len(),
    }))
}

fn unowned_ahead(control_root: &Path, own_seq: f64) -> QR<String> {
    Ok(list_queue_records(control_root)?
        .iter()
        .filter(|r| r.seq < own_seq && r.is_open() && !r.has_owner_lock())
        .map(|r| {
            let text = |key: &str| r.value.get(key).and_then(Value::as_str).unwrap_or("unknown");
            format!(
                " Request {} of worktree {} (requested {}) comes from an older bee and has no owner lock, so bee takes it out of the way only one hour after it last changed state.",
                r.seq as i64,
                text("worktree_id"),
                text("requested_at"),
            )
        })
        .collect())
}

/// frontOfLine — the oldest still-'queued' record.
fn front_of_line(control_root: &Path) -> QR<Option<QueueRecord>> {
    Ok(list_queue_records(control_root)?
        .into_iter()
        .find(|r| r.status() == Some("queued")))
}

// ─── processor lease (advisor condition C) ─────────────────────────────────

fn processor_resource_key() -> String {
    format!("path:{PROCESSOR_RESOURCE_ID}")
}

fn read_processor_lease_raw(control_root: &Path) -> Option<Value> {
    let (leases, _skipped) = lease_store::list_leases(control_root);
    let key = processor_resource_key();
    leases
        .into_iter()
        .find(|l| matches!(jget(l, "resource"), Some(Value::String(s)) if *s == key))
}

fn processor_request() -> Value {
    json!({ "type": "path", "id": PROCESSOR_RESOURCE_ID })
}

/// The `{ok:true, lease}` / `{ok:false, holder}` answer tryBecomeProcessor
/// gives. `tookOver` is unused by every current caller (runThroughQueue drops
/// it), so it is not modelled.
enum Processor {
    Acquired(Value),
    Held,
}

/// tryBecomeProcessor. `ttlSeconds` is always the module default here (no
/// caller overrides it), so the QUEUE_INVALID_TTL refusal is structurally
/// unreachable and is not modelled — the .mjs guard exists for library callers
/// this port has none of.
fn try_become_processor(
    control_root: &Path,
    session_id: &str,
    workspace_id: &str,
    ttl_seconds: f64,
    now: f64,
) -> QR<Processor> {
    if session_id.trim().is_empty() {
        return Err(QErr::Msg(
            "tryBecomeProcessor: sessionId is required.".to_string(),
        ));
    }
    let before = read_processor_lease_raw(control_root);
    lease_store::sweep_expired_leases(control_root, now);
    // `(before && Number.isFinite(before.epoch) ? before.epoch : 0) + 1`
    let prev_epoch = before
        .as_ref()
        .and_then(|b| jget(b, "epoch"))
        .and_then(|v| match v {
            Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
            _ => None,
        })
        .unwrap_or(0.0);
    let next_epoch = prev_epoch + 1.0;
    let request = json!({
        "type": "path",
        "id": PROCESSOR_RESOURCE_ID,
        "mode": "processor",
        "workflow_id": PROCESSOR_WORKFLOW_ID,
        "session_id": session_id.trim(),
        "workspace_id": workspace_id,
        "epoch": next_epoch,
        "ttl": ttl_seconds,
    });
    match lease_store::acquire_leases(control_root, &[request], now) {
        Ok(mut leases) if !leases.is_empty() => Ok(Processor::Acquired(leases.remove(0))),
        Ok(_) => Err(QErr::Ex), // structurally impossible (one request in, one out)
        Err(LeaseErr::Refused(r)) if r.code == "LEASE_HELD" => Ok(Processor::Held),
        Err(e) => Err(e.into()),
    }
}

/// renewProcessorLease — best-effort heartbeat, fenced on the acquired epoch.
fn renew_processor_lease(control_root: &Path, ttl_seconds: f64, presented_epoch: &Value) -> LR<Value> {
    lease_store::renew_lease(
        control_root,
        &processor_request(),
        ttl_seconds,
        now_ms(),
        Some(presented_epoch),
        lock::MAX_ATTEMPTS,
    )
}

/// releaseProcessorLease — fenced release, so a zombie cannot delete a
/// takeover's fresh lease. Always `.catch(() => {})` at the call site.
fn release_processor_lease(control_root: &Path, presented_epoch: &Value) {
    let _ = lease_store::release_lease(
        control_root,
        &processor_request(),
        Some(presented_epoch),
        lock::MAX_ATTEMPTS,
    );
}

/// checkProcessorLeaseEpoch — P3's primary fence. `String | null`, exactly the
/// contract worktree-store.mjs's checkMergeFence shares so the two compose.
pub(crate) fn check_processor_lease_epoch(control_root: &Path, expected_epoch: &Value) -> Option<String> {
    let expected = crate::jsjson::js_to_string(expected_epoch);
    let Some(current) = read_processor_lease_raw(control_root) else {
        return Some(format!(
            "the integration-queue processor lease disappeared (this processor acquired epoch {expected}) while its verify was running — released or swept out from under it"
        ));
    };
    let epoch_now = jget(&current, "epoch").cloned().unwrap_or(Value::Null);
    // Two Numbers compare by numeric value, not by serde_json's internal
    // PosInt/NegInt/Float variant — the presented epoch can be a freshly
    // computed float while the stored epoch parses back as an integer
    // literal; they are still the same JSON number.
    let epoch_matches = match (epoch_now.as_f64(), expected_epoch.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => &epoch_now == expected_epoch,
    };
    if epoch_matches {
        return None;
    }
    let session = jget(&current, "session_id")
        .map(crate::jsjson::js_to_string)
        .unwrap_or_else(|| "undefined".to_string());
    Some(format!(
        "the integration-queue processor lease was taken over while this processor's verify was running (epoch {expected} -> {}, now held by session \"{session}\") — this processor is a zombie",
        crate::jsjson::js_to_string(&epoch_now)
    ))
}

// ─── the drainer (advisor condition B) ─────────────────────────────────────

/// The hooks `runMerge` receives. `checkProcessorLease` is P3's first fence;
/// `on_verify_tick` is the renewal heartbeat P2 fires while the verify child
/// runs; `verify_tick_interval_ms` is how often.
pub(crate) struct Hooks<'a> {
    pub control_root: &'a Path,
    pub seq: f64,
    pub lease_epoch: Value,
    pub ttl_seconds: f64,
    pub verify_tick_interval_ms: f64,
}

impl Hooks<'_> {
    pub(crate) fn check_processor_lease(&self) -> Option<String> {
        check_processor_lease_epoch(self.control_root, &self.lease_epoch)
    }
    /// processAsOwner's onVerifyTick: a best-effort renew whose every failure
    /// is swallowed (the .mjs's own `catch {}` — a missed renewal is a
    /// liveness concern, never a correctness one).
    pub(crate) fn on_verify_tick(&self) {
        let _ = renew_processor_lease(self.control_root, self.ttl_seconds, &self.lease_epoch);
    }
}

/// The queue's own answer when the wait bound elapsed before this request
/// reached the front — advisor condition B's "NEVER reads as success".
pub(crate) struct QueueTimeout {
    pub result: Value,
    pub message: String,
}

pub(crate) enum Drain<T> {
    Ran(T),
    TimedOut(Box<QueueTimeout>),
}

/// runThroughQueue — the ONE entrypoint `bee worktree merge` calls.
///
/// `run_merge` performs the real merge and returns `(result, ok)`; `ok` drives
/// the terminal queue status ('done' vs 'failed'), matching the .mjs's
/// `result && result.ok === false ? 'failed' : 'done'`. A `run_merge` that
/// fails outright (Err) marks the record 'failed' with the thrown message in
/// `error`, exactly as processAsOwner's catch does, and re-raises.
pub(crate) fn run_through_queue<T>(
    control_root: &Path,
    worktree_id: &str,
    session_id: &str,
    workspace_id: &str,
    wait_bound_ms: f64,
    poll_interval_ms: f64,
    ttl_seconds: f64,
    renew_interval_ms: f64,
    run_merge: impl FnOnce(&Hooks<'_>) -> Result<(T, bool), String>,
) -> QR<Drain<T>> {
    let (record, owner) = enqueue_merge_request(control_root, worktree_id, session_id, &now_iso())?;

    let deadline = now_ms() + wait_bound_ms;
    let mut run_merge = Some(run_merge);
    loop {
        match abandon_dead_requests(control_root, record.seq) {
            Ok(()) | Err(QErr::LockBusy(_)) => {}
            Err(e) => return Err(e),
        }
        let front = front_of_line(control_root)?;
        if front.map(|f| f.seq) == Some(record.seq) {
            take_the_lease_of_the_dead(control_root);
            let holder = format!("{workspace_id}#{}", record.seq);
            let asked = match try_become_processor(control_root, session_id, &holder, ttl_seconds, now_ms()) {
                Err(QErr::LockBusy(_)) => Processor::Held,
                other => other?,
            };
            match asked {
                Processor::Acquired(lease) => {
                    let f = run_merge.take().expect("run_merge is consumed exactly once");
                    if let Ok(mut held) = OWNER_FOR_CHILDREN.lock() {
                        *held = owner.try_clone().ok();
                    }
                    let ran = process_as_owner(
                        control_root,
                        &record,
                        &lease,
                        ttl_seconds,
                        renew_interval_ms,
                        f,
                    );
                    if let Ok(mut held) = OWNER_FOR_CHILDREN.lock() {
                        *held = None;
                    }
                    return ran.map(Drain::Ran);
                }
                // Lease still held by a live processor from a PRIOR era — keep
                // waiting; a lost race alone never falls through to the
                // timeout check, only a genuinely elapsed waitBoundMs does.
                Processor::Held => {}
            }
        }
        if now_ms() >= deadline {
            let position = queue_position(control_root, record.seq)?;
            let unowned = unowned_ahead(control_root, record.seq)?;
            write_queue_status(
                control_root,
                record.seq,
                "timed_out",
                &[("finished_at", Value::String(now_iso()))],
            )?;
            let status = queue_status_for(control_root, record.seq)?
                .unwrap_or_else(|| "timed_out".to_string());
            let mut queue = Map::new();
            queue.insert("seq".into(), json!(record.seq));
            queue.insert("status".into(), Value::String(status.clone()));
            if let Some(p) = &position {
                queue.insert("position".into(), json!(p.position as f64));
                queue.insert("ahead".into(), json!(p.ahead as f64));
                queue.insert("total_open".into(), json!(p.total_open as f64));
            }
            let pos_disp = position
                .as_ref()
                .map(|p| p.position.to_string())
                .unwrap_or_else(|| "?".to_string());
            let ahead_disp = position
                .as_ref()
                .map(|p| p.ahead.to_string())
                .unwrap_or_else(|| "?".to_string());
            let message = format!(
                "the integration queue's wait bound ({}ms) elapsed before this merge request reached the front of the line — the merge did NOT run and nothing was committed. This request was at position {pos_disp} ({ahead_disp} ahead of it) and is now {status}, so it blocks no later merge — retry \"bee worktree merge\" to wait again, or check \"bee worktree list\" once the queue drains.{unowned}",
                crate::jsjson::js_f64_to_string(wait_bound_ms)
            );
            let mut result = Map::new();
            result.insert("ok".into(), Value::Bool(false));
            result.insert("code".into(), json!("INTEGRATION_QUEUE_TIMEOUT"));
            result.insert("merged".into(), Value::Bool(false));
            result.insert("queue".into(), Value::Object(queue));
            result.insert("message".into(), Value::String(message.clone()));
            return Ok(Drain::TimedOut(Box::new(QueueTimeout {
                result: Value::Object(result),
                message,
            })));
        }
        std::thread::sleep(std::time::Duration::from_millis(poll_interval_ms.max(0.0) as u64));
    }
}

/// processAsOwner — mark 'processing', run the merge with the lease hooks
/// live, then ALWAYS write a terminal status and release the lease (the .mjs's
/// `finally`), so a failing merge never leaves the queue or the lease stuck.
fn process_as_owner<T>(
    control_root: &Path,
    record: &QueueRecord,
    lease: &Value,
    ttl_seconds: f64,
    renew_interval_ms: f64,
    run_merge: impl FnOnce(&Hooks<'_>) -> Result<(T, bool), String>,
) -> QR<T> {
    write_queue_status(
        control_root,
        record.seq,
        "processing",
        &[("processing_started_at", Value::String(now_iso()))],
    )?;
    let lease_epoch = jget(lease, "epoch").cloned().unwrap_or(Value::Null);
    let hooks = Hooks {
        control_root,
        seq: record.seq,
        lease_epoch: lease_epoch.clone(),
        ttl_seconds,
        verify_tick_interval_ms: renew_interval_ms,
    };
    let outcome = run_merge(&hooks);
    let terminal = match &outcome {
        Ok((_, ok)) => write_queue_status(
            control_root,
            record.seq,
            if *ok { "done" } else { "failed" },
            &[("finished_at", Value::String(now_iso()))],
        ),
        Err(message) => write_queue_status(
            control_root,
            record.seq,
            "failed",
            &[
                ("finished_at", Value::String(now_iso())),
                ("error", Value::String(message.clone())),
            ],
        ),
    };
    // `finally { await releaseProcessorLease(...).catch(() => {}) }`
    release_processor_lease(control_root, &lease_epoch);
    let _ = abandon_dead_requests(control_root, record.seq);
    terminal?;
    match outcome {
        Ok((value, _)) => Ok(value),
        // The .mjs rethrows; bee.mjs's dispatcher then emitErrors `.message`.
        Err(message) => Err(QErr::Msg(message)),
    }
}

fn merger_record_path(control_root: &Path, session_id: &str) -> PathBuf {
    let safe: String = session_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    control_root.join(".bee").join("runtime").join("merged-by").join(format!("{safe}.json"))
}

pub(crate) fn record_merger(control_root: &Path, session_id: &str, feature: &str) {
    let path = merger_record_path(control_root, session_id);
    let written = path
        .parent()
        .map(std::fs::create_dir_all)
        .transpose()
        .map_err(|e| e.to_string())
        .and_then(|_| {
            write_json_atomic(
                &path,
                &json!({"session_id": session_id, "feature": feature, "merged_at": now_iso()}),
            )
            .map_err(|e| e.to_string())
        });
    if let Err(e) = written {
        eprintln!("warning: could not record the merging session for the handoff check: {e}");
    }
}

pub(crate) fn merged_feature_of(control_root: &Path, session_id: &str) -> Option<String> {
    let text = std::fs::read_to_string(merger_record_path(control_root, session_id)).ok()?;
    let record: Value = serde_json::from_str(&text).ok()?;
    record.get("feature").and_then(Value::as_str).map(str::to_string)
}
