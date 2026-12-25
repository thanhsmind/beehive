// herding::wave_ledger — the bee-side append-only wave ledger
// (herding-orchestration D10, docs/history/herding-orchestration/CONTEXT.md).
//
// D5 keeps the coordination core memoryless: it drives workers, waits, and
// aggregates, but writes nothing to disk. D10 puts exactly one record of a
// wave on the bee side instead — one append-only row per wave, in the shape
// `.bee/` already uses for `backlog.jsonl`, `decisions.jsonl` and
// `capture-queue.jsonl` (`crate::fsutil::append_jsonl`: compact JSON + "\n",
// opened for append, never rewritten in place). This module never imports
// from the fleet crate and the fleet crate never imports this module — the
// core records nothing, full stop.
//
// THE POINT OF THIS FILE IS OCCUPANCY, NOT THE RECORD. The cockpit's
// four-slot cap is enforced today by the control model counting herdr panes,
// and a working agent that never names its own pane leaves a slot looking
// free — a recorded Open Gap
// (docs/knowledge/areas/bee-herding/overview.md). `live_worker_count` below
// is the read side that lets `role-dispatch.md` §4 ask the ledger instead of
// counting panes.
//
// ─── Write shape ────────────────────────────────────────────────────────────
// One JSON object per line:
//   {"wave_id": "...", "started_at": "<RFC3339>",
//    "workers": [{"name", "pane_id", "worktree", "task",
//                 "outcome": <string|null>, "evidence": <string|null>}, ...]}
// `append_wave` writes one such line per call. A caller MAY append more than
// once for the same `wave_id` — once at dispatch time with `outcome: None`
// per worker (so occupancy is visible while the wave is still running), then
// again later once every outcome is known — and the file is still only ever
// appended to: no line is ever rewritten or deleted on disk (must_have: "the
// file is only ever appended to"). When a wave_id appears more than once,
// the LATER row supersedes the earlier one; the fold happens entirely at
// read time (`fold_waves_by_wave_id` below) — the earlier row's bytes stay
// on disk, untouched, forever, exactly like a stale row (see below).
//
// ─── Occupancy: a liveness question, not a timer question ──────────────────
// The ledger alone can say who SHOULD be occupying a slot (every worker in
// the fold's unresolved rows, i.e. still carrying `outcome: null`), but it
// cannot alone say who genuinely IS — a crashed dispatcher that never got to
// append a worker's outcome leaves that worker looking "unresolved" forever,
// indistinguishable, from the ledger's own bytes, from a worker that is
// simply still running. Resolving that requires a second source: the
// backend's actual live pane list (what `herdr pane list` reports right
// now, read from the bee side exactly as the cockpit already does — this
// module never imports the fleet crate to get it). `live_worker_count`
// crosses the fold's unresolved worker pane ids against that live list and
// counts the intersection: the ledger says who should be there, the live
// list says who is, and only a pane id in both counts as occupying a slot.
// This is correct at any age — a worker whose pane is still genuinely alive
// counts as live even 90 minutes in, and a worker whose pane has vanished
// from the live list does not count even seconds in.
//
// The one-hour `DEFAULT_STALE_AFTER_MS` timer is FALLBACK ONLY, used when
// the caller could not obtain a live pane list at all (herdr unreachable, a
// shape it can't parse, etc — `live_panes: None`). It is a strictly worse
// answer than the pane-list cross-check: it cannot tell an orphaned row from
// a worker that is still genuinely running past the bound, and this
// feature's own sessions have shown ordinary work outlives one hour. It errs
// toward false "live" over false "stale" only on that degraded path —
// undercounting occupancy on the fallback would let a new wave over-spawn on
// top of workers that are, in fact, still running, the exact failure D10
// exists to remove; overcounting on the fallback only ever costs a wave slot
// sitting idle a little longer than it has to. Every call that falls back is
// reported as `Occupancy::Fallback`, never silently folded into the same
// answer shape as a real cross-check.

use crate::fsutil::append_jsonl;
use crate::verbs::feedback::read_jsonl;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn wave_ledger_path(root: &Path) -> PathBuf {
    root.join(".bee").join("wave-ledger.jsonl")
}

/// One worker slot inside a wave row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WorkerRow {
    pub(crate) name: String,
    pub(crate) pane_id: String,
    pub(crate) worktree: String,
    pub(crate) task: String,
    /// `None` until the worker reports. Never rewritten once the row is on
    /// disk — see the module doc above.
    pub(crate) outcome: Option<String>,
    /// A pointer to the worker's evidence (a log path, a report path, a
    /// commit — whatever the caller's proof for this worker actually is),
    /// never the evidence itself.
    pub(crate) evidence: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) retryable: Option<bool>,
}

/// One wave: the row this module appends exactly once per wave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WaveRow {
    pub(crate) wave_id: String,
    /// RFC3339, e.g. `chrono::Utc::now()` formatted with `to_rfc3339()`.
    pub(crate) started_at: String,
    pub(crate) workers: Vec<WorkerRow>,
}

fn worker_row_to_json(w: &WorkerRow) -> Value {
    let mut obj = json!({
        "name": w.name,
        "pane_id": w.pane_id,
        "worktree": w.worktree,
        "task": w.task,
        "outcome": w.outcome,
        "evidence": w.evidence,
    });
    if let Some(r) = w.retryable {
        obj.as_object_mut().unwrap().insert("retryable".to_string(), Value::Bool(r));
    }
    obj
}

fn wave_row_to_json(row: &WaveRow) -> Value {
    json!({
        "wave_id": row.wave_id,
        "started_at": row.started_at,
        "workers": row.workers.iter().map(worker_row_to_json).collect::<Vec<_>>(),
    })
}

/// Append one wave row. Creates `.bee/wave-ledger.jsonl` (and its parents) on
/// first use, exactly like every other `.bee/*.jsonl` ledger
/// (`crate::fsutil::append_jsonl`). Calling this again for the same
/// `wave_id` is allowed — a caller may append once at dispatch time
/// (`outcome: None` per worker) and again once the wave completes; the
/// ledger stays append-only either way (this never rewrites or deletes a
/// line), and the later row supersedes the earlier one for that `wave_id`
/// at READ time (`fold_waves_by_wave_id`), never on disk.
pub(crate) fn append_wave(root: &Path, row: &WaveRow) -> std::io::Result<()> {
    append_jsonl(&wave_ledger_path(root), &wave_row_to_json(row))
}

fn worker_row_from_json(v: &Value) -> Option<WorkerRow> {
    let obj = v.as_object()?;
    Some(WorkerRow {
        name: obj.get("name")?.as_str()?.to_string(),
        pane_id: obj.get("pane_id")?.as_str()?.to_string(),
        worktree: obj.get("worktree")?.as_str()?.to_string(),
        task: obj.get("task")?.as_str()?.to_string(),
        outcome: obj.get("outcome").and_then(Value::as_str).map(str::to_string),
        evidence: obj.get("evidence").and_then(Value::as_str).map(str::to_string),
        retryable: obj.get("retryable").and_then(Value::as_bool),
    })
}

fn wave_row_from_json(v: &Value) -> Option<WaveRow> {
    let obj = v.as_object()?;
    let wave_id = obj.get("wave_id")?.as_str()?.to_string();
    let started_at = obj.get("started_at")?.as_str()?.to_string();
    let workers = obj
        .get("workers")?
        .as_array()?
        .iter()
        .filter_map(worker_row_from_json)
        .collect();
    Some(WaveRow { wave_id, started_at, workers })
}

/// Every wave row currently in the ledger. A corrupt LINE is skipped, never a
/// reason to refuse the rest of the file — the same fail-open shape every
/// other `.bee/*.jsonl` reader in this crate uses
/// (`crate::verbs::feedback::read_jsonl`, reused here rather than
/// reimplemented). A row whose JSON parses but is missing a required field
/// (no `wave_id`, no `started_at`, an unshaped worker) is skipped the same
/// way — it is exactly as unusable as a line that failed to parse at all.
pub(crate) fn read_waves(root: &Path) -> Vec<WaveRow> {
    read_jsonl(&wave_ledger_path(root))
        .rows
        .iter()
        .filter_map(wave_row_from_json)
        .collect()
}

/// The staleness bound: how long a worker with no outcome yet is still
/// trusted as live on the FALLBACK path, measured from its wave's
/// `started_at` — used only when the caller could not obtain a live pane
/// list at all (see the module doc's "Occupancy" section). One hour errs
/// toward false "live" over false "stale" on that degraded path only:
/// undercounting occupancy would let a new wave over-spawn on top of workers
/// that are, in fact, still running, which is the exact failure D10 removes;
/// overcounting only ever costs a wave slot sitting idle a little longer
/// than it has to. It is not the primary occupancy answer — a real pane-list
/// cross-check is always preferred when one is available.
pub(crate) const DEFAULT_STALE_AFTER_MS: i64 = 60 * 60 * 1000;

fn parse_rfc3339_ms(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|dt| dt.timestamp_millis())
}

/// A wave whose workers have ALL reported an outcome is closed — closed rows
/// are never live, regardless of age. An empty worker list is vacuously
/// closed (there is nothing left unresolved to go stale).
fn is_closed(row: &WaveRow) -> bool {
    row.workers.iter().all(|w| w.outcome.is_some())
}

/// FALLBACK ONLY (see `DEFAULT_STALE_AFTER_MS`). A row that is not closed is
/// live only while it is younger than `stale_after_ms`. A `started_at` this
/// module cannot parse fails CLOSED — never live — the same fail-closed
/// posture the choreography's own status model uses for `unverifiable`
/// (CONTEXT.md's Ordering Invariants).
fn is_live(row: &WaveRow, now_ms: i64, stale_after_ms: i64) -> bool {
    if is_closed(row) {
        return false;
    }
    match parse_rfc3339_ms(&row.started_at) {
        Some(started_ms) => now_ms.saturating_sub(started_ms) <= stale_after_ms,
        None => false,
    }
}

/// Every row in the ledger, folded by `wave_id`: when the same `wave_id`
/// appears more than once (a dispatch-time row later followed by a
/// completion-time row for the same wave), only the LAST occurrence in file
/// order is kept — the later row carries every worker's up-to-date state for
/// that wave, so it supersedes the earlier one entirely. Nothing on disk
/// changes; this is purely a read-time view over `read_waves`. This is what
/// closes ROOT CAUSE ONE: a worker that finishes is recorded in a later row
/// with its outcome filled in, and the fold makes that later row the only
/// one occupancy ever looks at.
fn fold_waves_by_wave_id(root: &Path) -> Vec<WaveRow> {
    let mut by_wave_id: HashMap<String, WaveRow> = HashMap::new();
    for row in read_waves(root) {
        by_wave_id.insert(row.wave_id.clone(), row);
    }
    by_wave_id.into_values().collect()
}

pub(crate) fn live_worker_worktrees(root: &Path, now_ms: i64, stale_after_ms: i64) -> Vec<String> {
    fold_waves_by_wave_id(root)
        .into_iter()
        .filter(|row| is_live(row, now_ms, stale_after_ms))
        .flat_map(|row| row.workers.into_iter())
        .filter(|w| w.outcome.is_none())
        .map(|w| w.worktree)
        .collect()
}

/// Occupancy's answer, tagged with how it was reached — never hidden behind
/// a bare number, so a caller (and a test) can tell a real cross-check from
/// the degraded fallback apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Occupancy {
    /// A live pane list was available: the fold's unresolved worker pane ids
    /// were crossed against it, and this is the size of that intersection.
    /// Correct at any age.
    Live(usize),
    /// No live pane list was available; `DEFAULT_STALE_AFTER_MS` decided
    /// instead. Degraded — see the module doc's "Occupancy" section.
    Fallback(usize),
}

impl Occupancy {
    pub(crate) fn count(self) -> usize {
        match self {
            Occupancy::Live(n) | Occupancy::Fallback(n) => n,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn is_fallback(self) -> bool {
        matches!(self, Occupancy::Fallback(_))
    }
}

/// The read side D10 exists for: how many worker slots does the ledger
/// believe are occupied right now?
///
/// `live_panes`, when `Some`, is the backend's actual live pane list (what
/// `herdr pane list` reports right now — read from the bee side, same as
/// the cockpit already does; this module never calls into the fleet crate
/// to get it). The fold's unresolved workers (`outcome: None`, after
/// `fold_waves_by_wave_id` has applied any later-row supersession) are
/// crossed against that list, and `Occupancy::Live` carries the size of the
/// intersection — correct regardless of a worker's age, which is what
/// closes ROOT CAUSE TWO.
///
/// `live_panes: None` means the caller could not obtain a live list at all;
/// `live_worker_count` then falls back to the `DEFAULT_STALE_AFTER_MS` timer
/// (`is_live`) exactly as before, and reports `Occupancy::Fallback` so the
/// degraded path is never mistaken for a real cross-check.
pub(crate) fn live_worker_count(
    root: &Path,
    live_panes: Option<&HashSet<String>>,
    now_ms: i64,
    stale_after_ms: i64,
) -> Occupancy {
    let waves = fold_waves_by_wave_id(root);
    match live_panes {
        Some(panes) => {
            let count = waves
                .iter()
                .flat_map(|row| row.workers.iter())
                .filter(|w| w.outcome.is_none() && panes.contains(&w.pane_id))
                .count();
            Occupancy::Live(count)
        }
        None => {
            let count = waves
                .iter()
                .filter(|row| is_live(row, now_ms, stale_after_ms))
                .map(|row| row.workers.iter().filter(|w| w.outcome.is_none()).count())
                .sum();
            Occupancy::Fallback(count)
        }
    }
}

/// `live_worker_count` at the current wall-clock time, always on the
/// degraded `Occupancy::Fallback` path (no `live_panes` argument). The D17
/// CLI verb (`bee herding occupancy`, `super::wave::occupancy`) wires a real
/// `live_panes` source (herdr's own pane list) itself and calls
/// `live_worker_count` directly instead of this convenience wrapper — kept
/// here as the fallback-only shape for a future caller with no pane-list
/// source of its own.
#[allow(dead_code)]
pub(crate) fn live_worker_count_now(root: &Path) -> Occupancy {
    live_worker_count(root, None, chrono::Utc::now().timestamp_millis(), DEFAULT_STALE_AFTER_MS)
}

/// The cap on worker names and outcomes returned in an empty-fleet verdict.
/// Keeps a huge wave from producing an unbounded string or report payload.
pub(crate) const EMPTY_FLEET_NAME_CAP: usize = 10;
#[allow(dead_code)]
pub(crate) const DEFAULT_EMPTY_FLEET_MAX_NAMES: usize = EMPTY_FLEET_NAME_CAP;

/// One worker's name and outcome reported as part of an empty-fleet verdict.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct EmptyFleetWorker {
    pub(crate) name: String,
    pub(crate) outcome: String,
}

impl EmptyFleetWorker {
    #[allow(dead_code)]
    pub(crate) fn new(name: impl Into<String>, outcome: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            outcome: outcome.into(),
        }
    }
}

/// The empty-fleet verdict for a closed wave in which no worker succeeded.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct EmptyFleet {
    pub(crate) wave_id: String,
    pub(crate) workers: Vec<EmptyFleetWorker>,
}

/// Pure predicate: is `row` an empty fleet?
///
/// A wave is an EMPTY FLEET when all three hold:
/// 1. It is closed by the existing `is_closed` predicate (every worker reported an outcome).
/// 2. It has at least one worker (a wave with zero workers launched nothing).
/// 3. No worker's outcome is "done".
///
/// Furthermore, a wave whose workers all carry "dry_run" did nothing real and is
/// NOT an empty fleet.
#[allow(dead_code)]
pub(crate) fn is_empty_fleet(row: &WaveRow) -> bool {
    if !is_closed(row) || row.workers.is_empty() {
        return false;
    }
    let has_done = row.workers.iter().any(|w| w.outcome.as_deref() == Some("done"));
    if has_done {
        return false;
    }
    let all_dry_run = row.workers.iter().all(|w| w.outcome.as_deref() == Some("dry_run"));
    !all_dry_run
}

/// Pure verdict over a single wave row, capping returned worker names at `max_names`.
#[allow(dead_code)]
pub(crate) fn empty_fleet_verdict_with_cap(row: &WaveRow, max_names: usize) -> Option<EmptyFleet> {
    if !is_empty_fleet(row) {
        return None;
    }
    let workers = row
        .workers
        .iter()
        .take(max_names)
        .map(|w| EmptyFleetWorker {
            name: w.name.clone(),
            outcome: w.outcome.clone().unwrap_or_default(),
        })
        .collect();
    Some(EmptyFleet {
        wave_id: row.wave_id.clone(),
        workers,
    })
}

/// Pure verdict over a single wave row, capping returned worker names at `EMPTY_FLEET_NAME_CAP`.
#[allow(dead_code)]
pub(crate) fn empty_fleet_verdict(row: &WaveRow) -> Option<EmptyFleet> {
    empty_fleet_verdict_with_cap(row, EMPTY_FLEET_NAME_CAP)
}

/// Pure verdict over folded waves, returning all waves that are empty fleets.
#[allow(dead_code)]
pub(crate) fn empty_fleet_verdicts(waves: &[WaveRow]) -> Vec<EmptyFleet> {
    waves.iter().filter_map(empty_fleet_verdict).collect()
}

/// Read and fold waves from the ledger at `root`, returning all empty fleets.
#[allow(dead_code)]
pub(crate) fn empty_fleet_waves(root: &Path) -> Vec<EmptyFleet> {
    empty_fleet_verdicts(&fold_waves_by_wave_id(root))
}


