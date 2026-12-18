// bee backlog — native port of the backlog verb group (bee.mjs
// handleBacklogCounts/Findings/Add/Propose/Pbi* + lib/backlog.mjs).
//
// Verbs served natively (exact argv shapes only — see each probe):
//   backlog counts     [--json]
//   backlog findings   --feature <v> [--text <v>] [--json]
//   backlog add        --type <v> --title <v> --severity <v> --layer <v>
//                      [--detail <v>] [--feature <v>] [--json]
//   backlog propose    --story <v> --cos <v> [--feature <v>] [--json]
//   backlog pbi add    --title <v> [--cos <v>] [--status <v>] [--feature <v>]
//                      [--id <v>] [--json]
//   backlog pbi status --id <v> --to <v> [--feature <v>] [--json]
//   backlog pbi amend  --id <v> [--title <v>] [--cos <v>] [--json]
//   backlog pbi list   [--status <v>] [--json]
//   backlog rank       [--write] [--json]
//   backlog badges     [--write] [--json]
//   backlog render     [--write] [--check] [--json]
//
// NOT BUILT (was: "still delegated to Node" — there is no Node):
//   - `backlog add --queue-submit ...` — the scoped git auto-commit path
//     (commitBacklogRow's spawnSync git calls). Without the flag Node never
//     touched git, which is the exact subset ported here. The flag is now
//     parsed and REFUSED BY NAME before any write, instead of falling through
//     to the dispatcher's "unsupported command shape" — which read as
//     "bee backlog add does not exist".
//   - within accepted shapes, most refusal paths still return None so Node's
//     byte-exact error text was preserved. Three groups no longer do, because
//     after the cutover a None told the caller the VERB was missing rather
//     than naming their mistake: an unknown PBI id in `pbi status` /
//     `pbi amend` (see run_pbi_status / run_pbi_amend), and every `add`
//     validation miss — missing/out-of-enum/over-length flags plus a failed
//     append (see add_refusal / run_add). The rest are pinned by
//     tests/registry_dispatch.rs, which walks every registry example.
//
// Additional delegation triggers (None before any output/write):
//   - linked-worktree roots, corrupt manifest-hash cache/config
//   - non-ASCII --feature/--text values (JS /i canonicalization + casefold)
//   - `findings` rows whose numbers fail the JS round-trip guard
//   - config product_root shapes Node warns about (non-string, missing dir,
//     drive-relative absolutes)
// The one replicated ERROR path is the backlog-pbi store-lock-busy refusal
// (BacklogPbiLockBusyError): delegating after the lock attempts would leave
// extra contention-telemetry writes behind, so the message is reproduced
// byte-for-byte instead.

use super::feedback::{
    backlog_allowed_type, emit_error, emit_success, find_ci, js_is_space, js_trim, js_truthy,
    now_iso, parse_shape, random_bytes, read_jsonl, require_flag, value_js_safe, ParsedArgs,
};
use crate::fsutil::append_jsonl;
use crate::jsjson;
use crate::lock::{acquire_store_lock_once, AcquireOnce};
use crate::registry::{check_manifest_drift, Drift};
use crate::roots::Roots;
use crate::state::read_config_raw;
use crate::textutil::char_len;
use crate::verbs::brief;
use crate::verbs::drivers::resolve_root_serving_granted;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use super::fix_at;

const PBI_STATUSES: [&str; 5] = ["proposed", "in-flight", "parked", "done", "declined"];
const BACKLOG_STATUSES: [&str; 3] = ["proposed", "in-flight", "done"];
const BACKLOG_SEVERITIES: [&str; 3] = ["P1", "P2", "P3"];
pub(crate) const BACKLOG_MAX_TITLE: usize = 200;
const BACKLOG_MAX_LAYER: usize = 40;
const BACKLOG_MAX_STORY: usize = 200;
const BACKLOG_MAX_COS: usize = 2000;

pub(crate) fn backlog_jsonl_path(root: &Path) -> PathBuf {
    root.join(".bee").join("backlog.jsonl")
}

// ─── event-sourced PBI fold (lib/backlog.mjs foldPbis) ─────────────────────

#[derive(Clone)]
struct Pbi {
    id: String,
    title: String,
    cos: String,
    status: String,
    feature: Option<String>,
}

struct Fold {
    /// Map insertion order (first-add order), like the JS Map.
    order: Vec<String>,
    items: HashMap<String, Pbi>,
    has_events: bool,
}

/// foldPbis: last-event-wins fold over kind:'pbi' rows.
///
/// CUTOVER (2026-08-01): this used to return None — delegate the whole
/// command — for a backlog.jsonl line only V8's JSON.parse could read (a lone
/// surrogate escape, ...). read_jsonl now skips such a line exactly as
/// lib/fsutil.mjs readJsonl skipped every other corrupt line, so the fold
/// always succeeds and the signature is infallible again.
fn fold_pbis(root: &Path) -> Fold {
    let read = read_jsonl(&backlog_jsonl_path(root));
    let mut fold = Fold { order: Vec::new(), items: HashMap::new(), has_events: false };
    for row in &read.rows {
        // JS lets arrays through `typeof row === 'object'`, but an array's
        // .kind is undefined — only real objects can be pbi rows.
        let Value::Object(m) = row else { continue };
        if m.get("kind").and_then(Value::as_str) != Some("pbi") {
            continue;
        }
        fold.has_events = true;
        let Some(id) = m.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
            continue;
        };
        let str_field = |name: &str| m.get(name).and_then(Value::as_str);
        match m.get("event").and_then(Value::as_str) {
            Some("add") => {
                if fold.items.contains_key(id) {
                    continue; // duplicate add refused — first add wins (D2)
                }
                let status = str_field("status")
                    .filter(|s| PBI_STATUSES.contains(s))
                    .unwrap_or("proposed");
                fold.items.insert(
                    id.to_string(),
                    Pbi {
                        id: id.to_string(),
                        title: str_field("title").unwrap_or("").to_string(),
                        cos: str_field("cos").unwrap_or("").to_string(),
                        status: status.to_string(),
                        feature: str_field("feature")
                            .filter(|s| !s.is_empty())
                            .map(str::to_string),
                    },
                );
                fold.order.push(id.to_string());
            }
            Some("status") => {
                let status = str_field("status")
                    .filter(|s| PBI_STATUSES.contains(s))
                    .map(str::to_string);
                let feature = str_field("feature").filter(|s| !s.is_empty()).map(str::to_string);
                if let Some(item) = fold.items.get_mut(id) {
                    if let Some(s) = status {
                        item.status = s;
                    }
                    if let Some(f) = feature {
                        item.feature = Some(f);
                    }
                }
            }
            Some("amend") => {
                let title = str_field("title").filter(|s| !s.is_empty()).map(str::to_string);
                let cos = str_field("cos").filter(|s| !s.is_empty()).map(str::to_string);
                if let Some(item) = fold.items.get_mut(id) {
                    if let Some(t) = title {
                        item.title = t;
                    }
                    if let Some(c) = cos {
                        item.cos = c;
                    }
                }
            }
            _ => {}
        }
    }
    fold
}

/// The fold item as bee.mjs emits it: {id, title, cos, status, feature}.
fn pbi_value(p: &Pbi) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), Value::String(p.id.clone()));
    m.insert("title".into(), Value::String(p.title.clone()));
    m.insert("cos".into(), Value::String(p.cos.clone()));
    m.insert("status".into(), Value::String(p.status.clone()));
    m.insert("feature".into(), p.feature.clone().map(Value::String).unwrap_or(Value::Null));
    Value::Object(m)
}

/// R6a: the PBI fold as `backlog pbi list --json` emits each record, for
/// IN-PROCESS callers (`bee herding classify-lane`, which used to spawn that
/// very command from Node). Fold order, not the list verb's sorted order —
/// the only caller looks an id up. The Option is kept for the out-of-crate
/// caller's shape; the fold itself can no longer fail (see fold_pbis).
pub(crate) fn fold_pbi_records(root: &Path) -> Option<Vec<Value>> {
    let fold = fold_pbis(root);
    Some(fold.order.iter().filter_map(|id| fold.items.get(id)).map(pbi_value).collect())
}

/// backlog-anchor D1 (a98e27c2): the folded PBI row whose `id` or `feature`
/// field WHOLE-matches `work` — the data source for `resolve_anchor`'s
/// fourth and last arm (`Anchor::Backlog`, verbs/knowledge/anchor.rs). Walks
/// the same first-add-wins fold `fold_pbi_records` exposes, in fold order,
/// so the first matching row wins deterministically. `None` when no row
/// matches or the store folds empty (an absent backlog.jsonl folds to zero
/// rows, never an error — same discipline `fold_pbis` already holds).
pub(crate) fn backlog_row_for_work(root: &Path, work: &str) -> Option<Value> {
    let fold = fold_pbis(root);
    fold.order.iter().find_map(|id| {
        let pbi = fold.items.get(id)?;
        let matches = pbi.id == work || pbi.feature.as_deref() == Some(work);
        matches.then(|| pbi_value(pbi))
    })
}

// ─── counts (readBacklogCounts: fold-first, legacy table fallback) ─────────

/// tokenKey: 'in-flight' -> 'inFlight'.
fn token_key(token: &str) -> String {
    let mut out = String::new();
    let mut chars = token.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '-' {
            if let Some(&n) = chars.peek()
                && n.is_ascii_lowercase() {
                    out.push(n.to_ascii_uppercase());
                    chars.next();
                    continue;
                }
            out.push('-');
        } else {
            out.push(c);
        }
    }
    out
}

/// splitRow: '|'-split, trimmed cells, bordering empties dropped.
fn split_row(line: &str) -> Vec<String> {
    let mut cells: Vec<String> = line.split('|').map(|c| js_trim(c).to_string()).collect();
    if cells.first().map(|c| c.is_empty()).unwrap_or(false) {
        cells.remove(0);
    }
    if cells.last().map(|c| c.is_empty()).unwrap_or(false) {
        cells.pop();
    }
    cells
}

/// normalizeStatus: strip bold/italic/code markup, trim, lowercase.
fn normalize_status(cell: &str) -> String {
    let stripped: String = cell.chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect();
    js_trim(&stripped).to_lowercase()
}

/// resolveProductRoot (lib/state.mjs), happy paths only: absent/empty ->
/// root; an existing-directory string resolves. Every warn path (non-string,
/// missing dir, drive-relative absolutes where Node's win32 isAbsolute and
/// Rust's disagree) delegates.
fn resolve_product_root(root: &Path) -> Option<PathBuf> {
    let config = read_config_raw(root);
    match config.get("product_root") {
        None | Some(Value::Null) => Some(root.to_path_buf()),
        Some(Value::String(s)) if s.is_empty() => Some(root.to_path_buf()),
        Some(Value::String(s)) => {
            let p = Path::new(s);
            if (s.starts_with('/') || s.starts_with('\\')) && !p.is_absolute() {
                return None;
            }
            let resolved = if p.is_absolute() { PathBuf::from(s) } else { lexical_resolve(root, s) };
            let is_dir = std::fs::metadata(&resolved).map(|m| m.is_dir()).unwrap_or(false);
            if is_dir {
                Some(resolved)
            } else {
                None // Node console.warns and still proceeds — delegate
            }
        }
        Some(_) => None, // non-string: Node console.warns
    }
}

/// path.resolve(root, rel) — lexical '..'/'.' normalization, both separators.
fn lexical_resolve(root: &Path, rel: &str) -> PathBuf {
    let mut out = root.to_path_buf();
    for part in rel.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p),
        }
    }
    out
}

/// legacyBacklogCounts: count docs/backlog.md table rows by Status column.
/// None only when the file is absent/unreadable.
fn legacy_counts(product_root: &Path) -> Option<Map<String, Value>> {
    let bytes = std::fs::read(product_root.join("docs").join("backlog.md")).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let mut counts: Vec<(&str, usize)> = BACKLOG_STATUSES.iter().map(|s| (*s, 0)).collect();
    let mut status_index: Option<usize> = None;
    for raw_line in text.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if !line.contains('|') {
            continue;
        }
        let cells = split_row(line);
        match status_index {
            None => {
                // The header row is the first table row carrying 'Status'.
                if let Some(idx) = cells.iter().position(|c| normalize_status(c) == "status") {
                    status_index = Some(idx);
                }
            }
            Some(idx) => {
                if cells.len() <= idx {
                    continue; // malformed row: skipped
                }
                let token = normalize_status(&cells[idx]);
                if let Some(entry) = counts.iter_mut().find(|(s, _)| *s == token) {
                    entry.1 += 1;
                }
            }
        }
    }
    let total: usize = counts.iter().map(|(_, n)| n).sum();
    let mut m = Map::new();
    for (s, n) in counts {
        m.insert(token_key(s), Value::from(n));
    }
    m.insert("total".into(), Value::from(total));
    Some(m)
}

/// foldedBacklogCounts: one entry per PBI_STATUSES value + total.
fn folded_counts(fold: &Fold) -> Map<String, Value> {
    let mut counts: Vec<(&str, usize)> = PBI_STATUSES.iter().map(|s| (*s, 0)).collect();
    for id in &fold.order {
        let item = &fold.items[id];
        if let Some(entry) = counts.iter_mut().find(|(s, _)| *s == item.status) {
            entry.1 += 1;
        }
    }
    let total: usize = counts.iter().map(|(_, n)| n).sum();
    let mut m = Map::new();
    for (s, n) in counts {
        m.insert(token_key(s), Value::from(n));
    }
    m.insert("total".into(), Value::from(total));
    m
}

fn counts_text(counts: &Map<String, Value>) -> String {
    let n = |key: &str| counts.get(key).map(jsjson::js_to_string).unwrap_or_default();
    format!(
        "PBI: {} done / {} in-flight / {} proposed ({} total)",
        n("done"),
        n("inFlight"),
        n("proposed"),
        n("total")
    )
}

// ─── findings (sqs-b2) ─────────────────────────────────────────────────────

/// matchesWholeToken: case-insensitive token occurrence with neither
/// neighbor in [\w-] (the lookaround form). Token is ASCII-guarded upstream.
fn matches_whole_token(haystacks: &[String], token: &str) -> bool {
    let word_or_hyphen = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let tb = token.as_bytes();
    haystacks.iter().any(|h| {
        let hb = h.as_bytes();
        let mut i = 0;
        while let Some(p) = find_ci(hb, tb, i) {
            let pre_ok = p == 0 || !word_or_hyphen(hb[p - 1]);
            let end = p + tb.len();
            let post_ok = end == hb.len() || !word_or_hyphen(hb[end]);
            if pre_ok && post_ok {
                return true;
            }
            i = p + 1;
        }
        false
    })
}

const FINDING_KINDS: [&str; 2] = ["friction", "finding"];

/// isBacklogFindingRow: kind:'pbi' never; kind OR type in {friction,finding}.
pub(crate) fn is_finding_row(row: &Value) -> bool {
    let Value::Object(m) = row else { return false };
    if m.get("kind").and_then(Value::as_str) == Some("pbi") {
        return false;
    }
    let hit = |name: &str| {
        m.get(name)
            .and_then(Value::as_str)
            .map(|s| FINDING_KINDS.contains(&s))
            .unwrap_or(false)
    };
    hit("kind") || hit("type")
}

/// The finding row `bee backlog add` appends — the ONE shape any writer uses.
///
/// Lifted out of [`run_add`] by mistake-fix-at D2 so `bee close` can file a
/// fix-at row through the same builder. The key order below is a contract:
/// the feedback digest and `bee backlog findings` read these rows, and two
/// builders would be two places for that order to drift. Validation stays
/// with the VERB (`add_refusal`) — a row built here is already trusted.
pub(crate) fn backlog_finding_row(
    ty: &str,
    title: &str,
    detail: &str,
    severity: &str,
    layer: &str,
    feature: &str,
) -> Map<String, Value> {
    // Row key order: ts, type, title, detail, severity, layer, feature.
    let mut line = Map::new();
    line.insert("ts".into(), Value::String(now_iso()));
    line.insert("type".into(), Value::String(ty.to_string()));
    line.insert("title".into(), Value::String(title.to_string()));
    line.insert("detail".into(), Value::String(detail.to_string()));
    line.insert("severity".into(), Value::String(severity.to_string()));
    line.insert("layer".into(), Value::String(layer.to_string()));
    line.insert("feature".into(), Value::String(feature.to_string()));
    line
}

#[cfg(test)]
pub(crate) fn backlog_finding_exists(root: &Path, feature: &str, layer: &str, title: &str) -> bool {
    read_jsonl(&backlog_jsonl_path(root)).rows.iter().any(|row| {
        if !is_finding_row(row) {
            return false;
        }
        let field = |name: &str| row.get(name).and_then(Value::as_str).unwrap_or("");
        field("feature") == feature && field("layer") == layer && field("title") == title
    })
}

pub(crate) fn current_epoch_finding_feature(root: &Path, layer: &str, title: &str) -> Option<String> {
    super::fix_at::Ledger::load(root)?.current_epoch_feature(layer, title)
}

/// matchesBacklogFeature: String(row.feature) whole-token match.
fn matches_feature(row: &Value, feature: &str) -> bool {
    let value = match row.get("feature") {
        None | Some(Value::Null) => return false, // row.feature != null
        Some(v) => jsjson::js_to_string(v),
    };
    if value.is_empty() {
        return false;
    }
    matches_whole_token(&[value], feature)
}

/// matchesBacklogText: any whitespace-split term substring-hits title/detail.
fn matches_text(row: &Value, text: &str) -> bool {
    let lowered = text.to_lowercase();
    let terms: Vec<&str> = lowered.split(js_is_space).filter(|t| !t.is_empty()).collect();
    if terms.is_empty() {
        return true;
    }
    let mut haystacks: Vec<String> = Vec::new();
    for key in ["title", "detail"] {
        match row.get(key) {
            None | Some(Value::Null) => {}
            Some(Value::String(s)) if s.is_empty() => {}
            Some(v) => haystacks.push(jsjson::js_to_string(v).to_lowercase()),
        }
    }
    terms.iter().any(|term| haystacks.iter().any(|h| h.contains(term)))
}

/// JS template coercion for a possibly-absent row field.
fn coerce_row_field(row: &Value, name: &str) -> String {
    match row.get(name) {
        Some(v) => jsjson::js_to_string(v),
        None => "undefined".to_string(),
    }
}

// ─── the backlog-pbi store lock (pic-1 / issue #55) ────────────────────────

const BACKLOG_PBI_LOCK_NAME: &str = "backlog-pbi";
const LOCK_RETRY_ATTEMPTS: u32 = 15;
const LOCK_RETRY_DELAY_MS: u64 = 20;

enum PbiAdd {
    Ok(Pbi),
    /// Any Node-side throw (validation, duplicate id, fold delegate, append
    /// failure) — return None so Node re-runs and owns the refusal.
    Delegate,
    /// Lock busy past the retry budget — replicated natively (see header).
    Busy(Option<Value>),
}

/// addPbi (lib/backlog.mjs): fold-read + id generate/check + append as one
/// critical section under the backlog-pbi store lock, 1+15 bounded attempts
/// at 20ms — the same cadence as withBacklogPbiLockSync.
fn add_pbi(
    root: &Path,
    requested_id: Option<&str>,
    title: &str,
    cos: &str,
    status: &str,
    feature: Option<&str>,
) -> PbiAdd {
    let title_trim = js_trim(title);
    if title_trim.is_empty() {
        return PbiAdd::Delegate; // "pbi add: --title is required..."
    }
    if !PBI_STATUSES.contains(&status) {
        return PbiAdd::Delegate; // invalid --status enum
    }
    let requested = requested_id.map(js_trim).filter(|s| !s.is_empty());
    let cos_trim = js_trim(cos);
    let feature_trim = feature.map(js_trim).filter(|s| !s.is_empty());

    // Pre-lock delegation probe: a deterministic duplicate id must delegate
    // WITHOUT acquiring the lock — acquiring writes an "acquired"
    // contention-telemetry row, and a write before returning None breaks the
    // no-output-before-decision contract. The same check re-runs under the
    // lock below for the (vanishingly rare) racing-writer case. (The fold
    // itself can no longer fail: an unparseable JSONL line is skipped, not
    // delegated.)
    {
        let fold = fold_pbis(root);
        if let Some(id) = requested
            && fold.items.contains_key(id) {
                return PbiAdd::Delegate; // duplicate add refused — Node's text
            }
    }

    let mut attempt = 0u32;
    let mut guard = loop {
        match acquire_store_lock_once(root, BACKLOG_PBI_LOCK_NAME) {
            AcquireOnce::Acquired(g) => break g,
            AcquireOnce::Busy { holder } => {
                if attempt >= LOCK_RETRY_ATTEMPTS {
                    return PbiAdd::Busy(holder);
                }
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(LOCK_RETRY_DELAY_MS));
            }
        }
    };

    let outcome = (|| {
        let fold = fold_pbis(root);
        let final_id = match requested {
            Some(id) => {
                if fold.items.contains_key(id) {
                    return PbiAdd::Delegate; // duplicate add refused
                }
                id.to_string()
            }
            None => {
                let mut generated = None;
                for _ in 0..16 {
                    let candidate = format!("p-{}", super::feedback::hex_lower(&random_bytes(4)));
                    if !fold.items.contains_key(candidate.as_str()) {
                        generated = Some(candidate);
                        break;
                    }
                }
                match generated {
                    Some(id) => id,
                    None => return PbiAdd::Delegate, // exhausted (unreachable)
                }
            }
        };
        // Event key order: ts, kind, event, id, title, status[, cos][, feature].
        let mut event = Map::new();
        event.insert("ts".into(), Value::String(now_iso()));
        event.insert("kind".into(), Value::String("pbi".into()));
        event.insert("event".into(), Value::String("add".into()));
        event.insert("id".into(), Value::String(final_id.clone()));
        event.insert("title".into(), Value::String(title_trim.to_string()));
        event.insert("status".into(), Value::String(status.to_string()));
        if !cos_trim.is_empty() {
            event.insert("cos".into(), Value::String(cos_trim.to_string()));
        }
        if let Some(f) = feature_trim {
            event.insert("feature".into(), Value::String(f.to_string()));
        }
        if append_jsonl(&backlog_jsonl_path(root), &Value::Object(event)).is_err() {
            return PbiAdd::Delegate;
        }
        PbiAdd::Ok(Pbi {
            id: final_id,
            title: title_trim.to_string(),
            cos: cos_trim.to_string(),
            status: status.to_string(),
            feature: feature_trim.map(str::to_string),
        })
    })();
    guard.release();
    outcome
}

/// BacklogPbiLockBusyError's message, byte-for-byte.
fn lock_busy_message(holder: &Option<Value>) -> String {
    let who = match holder {
        Some(Value::Object(h)) => {
            let get = |key: &str| match h.get(key) {
                None | Some(Value::Null) => "unknown".to_string(), // ?? 'unknown'
                Some(v) => jsjson::js_to_string(v),
            };
            format!("pid={} session={} since {}", get("pid"), get("session"), get("ts"))
        }
        _ => "unknown holder".to_string(),
    };
    format!("backlog-pbi store lock busy: held by {who}")
}

// ─── dispatch ──────────────────────────────────────────────────────────────

struct Ctx {
    root: PathBuf,
    docs: PathBuf,
    drift: Drift,
}

/// Root + manifest-drift preamble. Err(code) is the no-root exit; Ok(None)
/// delegates.
fn preamble(cmd: &str, pre_json: bool, t0: Instant) -> Result<Option<Ctx>, ExitCode> {
    let Ok(cwd) = std::env::current_dir() else { return Ok(None) };
    preamble_at(&cwd, cmd, pre_json, t0)
}

fn preamble_at(
    cwd: &Path,
    cmd: &str,
    pre_json: bool,
    t0: Instant,
) -> Result<Option<Ctx>, ExitCode> {
    let (resolved, here) = resolve_root_serving_granted(cwd);
    let root = match resolved {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => return Err(emit_unsupported_root(cwd, cmd, pre_json, t0, &why)),
        Roots::None => return Err(emit_no_root_error(cwd, cmd, pre_json, t0)),
    };
    let drift = check_manifest_drift(&root);
    let docs = here.unwrap_or_else(|| root.clone());
    Ok(Some(Ctx { root, docs, drift }))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "backlog" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    match verb {
        "counts" => run_counts(parse_shape(&args[2..], &[])?, t0),
        "findings" => run_findings(parse_shape(&args[2..], &["feature", "text"])?, t0),
        // `--queue-submit` is a BOOLEAN flag, and parse_shape only knows
        // value flags — leaving it in the token stream made it swallow the
        // next token (or fail outright), so the whole call came back as an
        // unknown command shape. It is lifted out here and refused by name in
        // run_add, after the root is known.
        "add" => {
            let rest: Vec<OsString> = args[2..].to_vec();
            let queue_submit = rest.iter().any(is_queue_submit);
            let filtered: Vec<OsString> =
                rest.into_iter().filter(|a| !is_queue_submit(a)).collect();
            run_add(
                parse_shape(&filtered, &["type", "title", "severity", "layer", "detail", "feature"])?,
                queue_submit,
                t0,
            )
        }
        "propose" => run_propose(parse_shape(&args[2..], &["story", "cos", "feature", "brief-file"])?, t0),
        "briefs" => run_briefs(parse_shape(&args[2..], &["id"])?, t0),
        "pbi" => {
            let sub = args.get(2)?.to_str()?;
            let rest = &args[3..];
            match sub {
                "add" => run_pbi_add(
                    parse_shape(rest, &["title", "cos", "status", "feature", "id", "brief-file"])?,
                    t0,
                ),
                "status" => run_pbi_status(parse_shape(rest, &["id", "to", "feature"])?, t0),
                "amend" => run_pbi_amend(parse_shape(rest, &["id", "title", "cos"])?, t0),
                "list" => run_pbi_list(parse_shape(rest, &["status"])?, t0),
                _ => None,
            }
        }
        "fix-at" => {
            let sub = args.get(2)?.to_str()?;
            let rest = &args[3..];
            match sub {
                "close" => run_fix_at_close(
                    parse_shape(rest, &["layer", "title", "guard", "guard-cmd", "red-proof", "commit", "kept"])?,
                    t0,
                ),
                "verify" => run_fix_at_verify(parse_shape(rest, &[])?, t0),
                "next" => run_fix_at_next(parse_shape(rest, &[])?, t0),
                "promote" => run_fix_at_promote(parse_shape(rest, &[])?, t0),
                _ => None,
            }
        }
        "rank" => run_rank(&args[2..], t0),
        "badges" => run_badges(&args[2..], t0),
        "render" => run_render(&args[2..], t0),
        _ => None, // unknown verbs stay delegated
    }
}

fn run_counts(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let ctx = match preamble("backlog counts", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let fold = fold_pbis(&ctx.root);
    let (result, text) = if fold.has_events {
        let counts = folded_counts(&fold);
        let text = counts_text(&counts);
        (Value::Object(counts), text)
    } else {
        let product_root = resolve_product_root(&ctx.root)?;
        match legacy_counts(&product_root) {
            None => (Value::Null, "No docs/backlog.md found.".to_string()),
            Some(counts) => {
                let text = counts_text(&counts);
                (Value::Object(counts), text)
            }
        }
    };
    Some(emit_success(&ctx.root, "backlog counts", parsed.json, &ctx.drift, &result, &text, t0))
}

fn run_findings(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let feature = require_flag(&parsed, "feature")?.to_string();
    if !feature.is_ascii() {
        return None; // JS /i canonicalization beyond ASCII — delegate
    }
    // `flags.text !== undefined && !== true ? String(flags.text) : null` —
    // '' stays '' (falsy: filter disabled), matching Node.
    let text_filter = parsed.flags.get("text").cloned();
    if let Some(t) = &text_filter
        && !t.is_ascii() {
            return None;
        }
    let ctx = match preamble("backlog findings", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    // CUTOVER: a row only V8 could parse used to delegate here; read_jsonl
    // skips it now, exactly as Node's readJsonl skipped any corrupt line, so
    // the remaining rows still render.
    let read = read_jsonl(&backlog_jsonl_path(&ctx.root));
    let findings: Vec<Value> = read
        .rows
        .into_iter()
        .filter(|row| {
            if !is_finding_row(row) || !matches_feature(row, &feature) {
                return false;
            }
            match &text_filter {
                Some(t) if !t.is_empty() => matches_text(row, t),
                _ => true,
            }
        })
        .collect();
    if !findings.iter().all(value_js_safe) {
        return None; // rows echo verbatim — numbers must round-trip like JS
    }
    let text = if findings.is_empty() {
        format!("No friction/finding rows for feature \"{feature}\".")
    } else {
        findings
            .iter()
            .map(|f| {
                let severity = match f.get("severity") {
                    Some(v) if js_truthy(v) => jsjson::js_to_string(v),
                    _ => "—".to_string(),
                };
                format!("[{severity}] {}", coerce_row_field(f, "title"))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut result = Map::new();
    result.insert("findings".into(), Value::Array(findings));
    Some(emit_success(
        &ctx.root,
        "backlog findings",
        parsed.json,
        &ctx.drift,
        &Value::Object(result),
        &text,
        t0,
    ))
}

fn is_queue_submit(arg: &OsString) -> bool {
    arg.to_str()
        .is_some_and(|s| s == "--queue-submit" || s.starts_with("--queue-submit="))
}

const BACKLOG_ADD_REQUIRED: [&str; 4] = ["type", "title", "severity", "layer"];

/// The one validation problem `bee backlog add` refuses this argv for, already
/// worded for the caller — or None when the argv is good.
///
/// WHY THIS IS A PURE FUNCTION. Every one of these misses used to
/// `return None`, the old "delegate to Node" signal. Node is gone, so None fell
/// through to the router's generic `unsupported_argument_shape` diagnosis,
/// which reads the argv from the outside and gets it wrong twice: it claimed
/// the required arguments were all present (the registry entry declared
/// `required: []` — bah-2 fixed that declaration, so `bee backlog add --help`
/// now stars all four), and it blames "an optional flag, a flag value, or a
/// target that does not exist". Only this function knows which flag is actually
/// at fault, so the message is built here and emitted by run_add — the verb
/// answers first, so the router's `missing_required_argument` branch is the
/// fallback that never fires for a served `backlog add`.
///
/// `BACKLOG_ADD_REQUIRED` above and the registry entry's `parameters.required`
/// are the same four names; keep them in step.
fn add_refusal(parsed: &ParsedArgs) -> Option<String> {
    const HELP: &str = "`bee backlog add --help` for every accepted flag and its type.";
    let missing: Vec<String> = BACKLOG_ADD_REQUIRED
        .iter()
        .filter(|name| require_flag(parsed, name).is_none())
        .map(|name| format!("--{name}"))
        .collect();
    if !missing.is_empty() {
        let word = if missing.len() == 1 { "flag" } else { "flags" };
        return Some(format!(
            "bee backlog add: missing required {word} {}. All four of --type, --title, --severity \
             and --layer are required. Nothing was written. FIX: {HELP}",
            missing.join(", ")
        ));
    }
    let ty = require_flag(parsed, "type")?;
    let title = require_flag(parsed, "title")?;
    let severity = require_flag(parsed, "severity")?;
    let layer = require_flag(parsed, "layer")?;
    if !backlog_allowed_type(ty) {
        return Some(format!(
            "bee backlog add: --type \"{ty}\" is not a backlog row type. Nothing was written. \
             FIX: {HELP}"
        ));
    }
    if ty == "backlog-closed" && layer.starts_with("fix-at:") {
        return Some(
            "bee backlog add: --type backlog-closed is not accepted on a fix-at layer: a close \
             needs proof. Nothing was written. FIX: bee backlog fix-at close --layer <layer> \
             --title <title> --guard <what stops it> --guard-cmd <command> --red-proof <text>."
                .to_string(),
        );
    }
    if !BACKLOG_SEVERITIES.contains(&severity) {
        return Some(format!(
            "bee backlog add: --severity \"{severity}\" is not one of P1|P2|P3. Nothing was \
             written. FIX: re-run with --severity P1, --severity P2 or --severity P3."
        ));
    }
    for (flag, value, limit) in [
        ("--title", title, BACKLOG_MAX_TITLE),
        ("--layer", layer, BACKLOG_MAX_LAYER),
    ] {
        let len = char_len(value);
        if len > limit {
            return Some(format!(
                "bee backlog add: {flag} is {len} characters, over the {limit}-character limit. \
                 Nothing was written. FIX: shorten {flag} to {limit} characters or fewer and \
                 re-run; put the long version in --detail, which has no limit."
            ));
        }
    }
    None
}

fn refuse_add(root: &Path, use_json: bool, msg: &str, t0: Instant) -> ExitCode {
    crate::errors::note_refusal(msg);
    emit_error(root, "backlog add", use_json, msg, t0)
}

fn run_add(parsed: ParsedArgs, queue_submit: bool, t0: Instant) -> Option<ExitCode> {
    // The root comes FIRST: emit_error needs it, and a caller standing outside
    // a bee repo must hear about the missing/unsupported root before hearing
    // anything about their flags.
    let ctx = match preamble("backlog add", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    // --queue-submit is the scoped git auto-commit path (commitBacklogRow's
    // spawnSync git calls). It was never ported, and after the Node deletion
    // the flag turned the whole call into "unsupported command shape" — which
    // reads as "bee backlog add does not exist". Refuse the FLAG by name, and
    // refuse BEFORE the append so the caller is never left wondering whether
    // the row landed.
    if queue_submit {
        let msg = "bee backlog add: --queue-submit is not built into this binary (the scoped git \
                   auto-commit path was never ported off Node). Nothing was written. FIX: re-run \
                   without --queue-submit and commit .bee/backlog.jsonl yourself."
            .to_string();
        return Some(refuse_add(&ctx.root, parsed.json, &msg, t0));
    }
    // Every validation refusal below the root: named by the caller's own flag,
    // and always BEFORE the append, so `.bee/backlog.jsonl` is byte-identical
    // afterwards — exactly what the help text promises.
    if let Some(msg) = add_refusal(&parsed) {
        return Some(refuse_add(&ctx.root, parsed.json, &msg, t0));
    }
    let ty = require_flag(&parsed, "type")?;
    let title = require_flag(&parsed, "title")?;
    let severity = require_flag(&parsed, "severity")?;
    let layer = require_flag(&parsed, "layer")?;
    // `flags.detail !== undefined && !== true ? String(flags.detail) : ''`.
    let detail = parsed.flags.get("detail").cloned().unwrap_or_default();
    let feature = parsed.flags.get("feature").cloned().unwrap_or_default();
    let line = backlog_finding_row(ty, title, &detail, severity, layer, &feature);
    let path = backlog_jsonl_path(&ctx.root);
    if append_jsonl(&path, &Value::Object(line.clone())).is_err() {
        // The one refusal that cannot promise "nothing was written": the write
        // itself is what failed, and a partial line may be on disk.
        let msg = format!(
            "bee backlog add: could not write the row to {}. FIX: check that the file and its \
             .bee/ directory are writable, read the last line of the file to see whether a \
             partial row landed, then re-run.",
            path.display()
        );
        return Some(refuse_add(&ctx.root, parsed.json, &msg, t0));
    }
    // No --queue-submit in the accepted shapes, so commitBacklogRow returns
    // {committed:false, sha:null} without ever invoking git.
    let mut result = line;
    result.insert("committed".into(), Value::Bool(false));
    let text = format!("Appended {severity} {ty} row to .bee/backlog.jsonl: \"{title}\"");
    Some(emit_success(
        &ctx.root,
        "backlog add",
        parsed.json,
        &ctx.drift,
        &Value::Object(result),
        &text,
        t0,
    ))
}

const GUARD_TIMEOUT: Duration = Duration::from_secs(600);
const GUARD_PREFIX: &str = "Guard: ";
const FIX_AT_LAYERS_HELP: &str = "fix-at:check, fix-at:architecture or fix-at:rejudge";

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    })
}

fn output_tail(text: &str) -> String {
    let lines: Vec<&str> = text.trim().lines().collect();
    let joined = lines[lines.len().saturating_sub(8)..].join("\n");
    let chars: Vec<char> = joined.chars().collect();
    chars[chars.len().saturating_sub(800)..].iter().collect()
}

fn run_guard(cmd: &str, cwd: &Path) -> Result<(), String> {
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start: {e}"))?;
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let deadline = Instant::now() + GUARD_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("timed out after {} s", GUARD_TIMEOUT.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("could not be waited on: {e}")),
        }
    };
    if status.success() {
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    text.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    let code = status.code().map(|c| c.to_string()).unwrap_or_else(|| "a signal".to_string());
    Err(format!("exited with {code}\n{}", output_tail(&text)))
}

fn backlog_closed_row(title: &str, layer: &str, feature: &str, guard: &str, guard_cmd: &str, red_proof: &str, commit: &str) -> Map<String, Value> {
    let mut row = backlog_finding_row("backlog-closed", title, guard, "P3", layer, feature);
    row.insert("guard".into(), Value::String(guard.to_string()));
    row.insert("guard_cmd".into(), Value::String(guard_cmd.to_string()));
    row.insert("red_proof".into(), Value::String(red_proof.to_string()));
    row.insert("commit".into(), Value::String(commit.to_string()));
    row
}

fn run_fix_at_close(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    const CMD: &str = "backlog fix-at close";
    let ctx = match preamble(CMD, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let refuse = |msg: String| Some(emit_error(&ctx.root, CMD, parsed.json, &msg, t0));
    let flag = |name: &str| parsed.flags.get(name).map(|v| v.trim()).unwrap_or("");
    let layer = flag("layer");
    let title = flag("title");
    if layer.is_empty() || title.is_empty() {
        return refuse(format!(
            "bee {CMD}: --layer and --title are required. Nothing was written. FIX: name the group, \
             --layer one of {FIX_AT_LAYERS_HELP} and --title its title."
        ));
    }
    if !fix_at::LAYERS.contains(&layer) {
        return refuse(format!(
            "bee {CMD}: --layer \"{layer}\" is not a fix-at layer. Nothing was written. FIX: use {FIX_AT_LAYERS_HELP}."
        ));
    }
    let Some(ledger) = fix_at::Ledger::load(&ctx.root) else {
        return refuse(format!("bee {CMD}: .bee/backlog.jsonl could not be read. Nothing was written."));
    };
    let Some(group) = ledger.find(layer, title) else {
        return refuse(format!(
            "bee {CMD}: no fix-at group named \"{title}\" on {layer}. Nothing was written. FIX: copy the layer \
             and title from bee backlog fix-at next."
        ));
    };
    if group.state == fix_at::GroupState::Closed && group.guard_cmd().is_some() {
        return refuse(format!(
            "bee {CMD}: the group \"{}\" on {layer} is already Closed. Nothing was written. FIX: bee backlog \
             fix-at verify re-runs its guard; a recurrence reopens it.",
            group.title
        ));
    }
    let kept = flag("kept");
    let (guard, guard_cmd, red_proof) = if parsed.flags.contains_key("kept") {
        if layer != fix_at::REJUDGE {
            return refuse(format!(
                "bee {CMD}: --kept only closes a {} group. Nothing was written. FIX: pass --guard, \
                 --guard-cmd and --red-proof.",
                fix_at::REJUDGE
            ));
        }
        if kept.is_empty() {
            return refuse(format!("bee {CMD}: --kept needs the reason the soft label stands. Nothing was written."));
        }
        if ["guard", "guard-cmd", "red-proof"].iter().any(|n| parsed.flags.contains_key(*n)) {
            return refuse(format!(
                "bee {CMD}: --kept replaces --guard, --guard-cmd and --red-proof; pass one set, not both. Nothing was written."
            ));
        }
        (format!("kept: {kept}"), "", "")
    } else {
        let recorded = group.guard_cmd();
        let missing: Vec<String> = ["guard", "guard-cmd", "red-proof"]
            .iter()
            .filter(|n| flag(n).is_empty() && !(**n == "guard-cmd" && recorded.is_some()))
            .map(|n| format!("--{n}"))
            .collect();
        if !missing.is_empty() {
            return refuse(format!(
                "bee {CMD}: {} must not be empty. A close without proof is the free text this verb replaces. \
                 Nothing was written. FIX: name the guard, the command that runs it and the red proof.",
                missing.join(", ")
            ));
        }
        let supplied = flag("guard-cmd");
        if let Some(rec) = recorded
            && !supplied.is_empty()
            && supplied != rec
        {
            return refuse(format!(
                "bee {CMD}: --guard-cmd `{supplied}` is not the replay recorded for the group \"{}\" (`{rec}`). \
                 Nothing was written. FIX: drop --guard-cmd; the close replays the recorded one.",
                group.title
            ));
        }
        (flag("guard").to_string(), recorded.unwrap_or(supplied), flag("red-proof"))
    };
    if !guard_cmd.is_empty()
        && let Err(why) = run_guard(guard_cmd, &ctx.docs)
    {
        return refuse(format!(
            "bee {CMD}: --guard-cmd `{guard_cmd}` {why}\nNothing was written. FIX: make the guard pass from the repo root, then re-run."
        ));
    }
    let feature = group.features.first().map(String::as_str).unwrap_or(fix_at::UNATTRIBUTED);
    let mut row = backlog_closed_row(&group.title, layer, feature, &guard, guard_cmd, red_proof, flag("commit"));
    if !guard_cmd.is_empty() {
        row.insert("replay_exit".into(), Value::from(0));
    }
    let path = backlog_jsonl_path(&ctx.root);
    if append_jsonl(&path, &Value::Object(row.clone())).is_err() {
        return refuse(format!("bee {CMD}: could not write the row to {}.", path.display()));
    }
    let text = format!("Closed fix-at group \"{}\" on {layer}: {guard}", group.title);
    Some(emit_success(&ctx.root, CMD, parsed.json, &ctx.drift, &Value::Object(row), &text, t0))
}

fn run_fix_at_verify(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    const CMD: &str = "backlog fix-at verify";
    let ctx = match preamble(CMD, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let ledger = fix_at::Ledger::load(&ctx.root).unwrap_or_default();
    let path = backlog_jsonl_path(&ctx.root);
    let mut green = 0usize;
    let mut unverifiable: Vec<Value> = Vec::new();
    let mut red: Vec<Value> = Vec::new();
    for group in ledger.groups.iter().filter(|g| g.state == fix_at::GroupState::Closed) {
        let entry = |extra: Option<&str>| {
            let mut m = Map::new();
            m.insert("layer".into(), Value::String(group.layer.clone()));
            m.insert("title".into(), Value::String(group.title.clone()));
            if let Some(why) = extra {
                m.insert("detail".into(), Value::String(why.to_string()));
            }
            Value::Object(m)
        };
        let Some(cmd) = group.guard_cmd() else {
            unverifiable.push(entry(None));
            continue;
        };
        match run_guard(cmd, &ctx.docs) {
            Ok(()) => green += 1,
            Err(why) => {
                let detail = format!("guard went red: {cmd}");
                let row = backlog_finding_row("finding", &group.title, &detail, "P3", &group.layer, &group.owner());
                let _ = append_jsonl(&path, &Value::Object(row));
                red.push(entry(Some(&why)));
            }
        }
    }
    let outcome = if red.is_empty() { "clean" } else { "red" };
    let note = format!(
        "{outcome} — {green} guard(s) green, {} red, {} unverifiable",
        red.len(),
        unverifiable.len()
    );
    let _ = crate::audit::append(&ctx.root, "fix-at-upkeep", "upkeep", None, &note, "bee backlog fix-at verify", None);
    let mut lines = vec![note.clone()];
    for r in &red {
        lines.push(format!("  red: {} — {}", r["title"].as_str().unwrap_or(""), r["layer"].as_str().unwrap_or("")));
    }
    for u in &unverifiable {
        lines.push(format!("  unverifiable: {} — {}", u["title"].as_str().unwrap_or(""), u["layer"].as_str().unwrap_or("")));
    }
    let mut result = Map::new();
    result.insert("green".into(), Value::from(green));
    result.insert("red".into(), Value::Array(red.clone()));
    result.insert("unverifiable".into(), Value::Array(unverifiable));
    let code = emit_success(&ctx.root, CMD, parsed.json, &ctx.drift, &Value::Object(result), &lines.join("\n"), t0);
    Some(if red.is_empty() { code } else { ExitCode::FAILURE })
}

fn run_fix_at_next(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    const CMD: &str = "backlog fix-at next";
    let ctx = match preamble(CMD, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let ledger = fix_at::Ledger::load(&ctx.root).unwrap_or_default();
    let (group, text) = match ledger.top() {
        None => (Value::Null, "No open fix-at group.".to_string()),
        Some(g) => (
            serde_json::json!({
                "layer": g.layer,
                "title": g.title,
                "state": g.state.name(),
                "findings": g.findings,
                "oldest_open_ts": g.oldest_open_ts,
            }),
            format!("[{}] {} — {} ({} finding(s))", g.state.name(), g.layer, g.title, g.findings),
        ),
    };
    let mut result = Map::new();
    result.insert("group".into(), group);
    Some(emit_success(&ctx.root, CMD, parsed.json, &ctx.drift, &Value::Object(result), &text, t0))
}

pub(crate) enum Promoted {
    Filed(Value),
    Pending(String),
    NoDebt,
    Failed(String),
}

pub(crate) fn promote_guard(root: &Path) -> Promoted {
    let Some(ledger) = fix_at::Ledger::load(root) else { return Promoted::NoDebt };
    let Some(top) = ledger.top() else { return Promoted::NoDebt };
    let fold = fold_pbis(root);
    let open = fold.order.iter().filter_map(|id| fold.items.get(id)).find(|p| {
        p.title.starts_with(GUARD_PREFIX) && matches!(p.status.as_str(), "proposed" | "in-flight")
    });
    if let Some(p) = open {
        return Promoted::Pending(format!("{} ({}, {})", p.title, p.id, p.status));
    }
    let title = format!("{GUARD_PREFIX}{}", top.title);
    let cos = format!(
        "Build the guard that stops this {} {} mistake ({} finding(s)): a lint, helper, test, hook or doctor row. \
         Close it with: bee backlog fix-at close --layer {} --title \"{}\" --guard <what stops it> \
         --guard-cmd <command> --red-proof <text>",
        top.state.name(),
        top.layer,
        top.findings,
        top.layer,
        top.title
    );
    match add_pbi(root, None, &title, &cos, "proposed", None) {
        PbiAdd::Ok(item) => Promoted::Filed(pbi_value(&item)),
        PbiAdd::Delegate => Promoted::Failed("the PBI could not be written".to_string()),
        PbiAdd::Busy(holder) => Promoted::Failed(lock_busy_message(&holder)),
    }
}

fn run_fix_at_promote(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    const CMD: &str = "backlog fix-at promote";
    let ctx = match preamble(CMD, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    match promote_guard(&ctx.root) {
        Promoted::Filed(item) => {
            let text = format!("Proposed {}: \"{}\"", item["id"].as_str().unwrap_or(""), item["title"].as_str().unwrap_or(""));
            Some(emit_success(&ctx.root, CMD, parsed.json, &ctx.drift, &item, &text, t0))
        }
        Promoted::Pending(open) => {
            let msg = format!(
                "bee {CMD}: the Guard PBI {open} is still proposed or in flight; one at a time. Nothing was written. \
                 FIX: finish it with bee backlog fix-at close, then promote again."
            );
            Some(emit_error(&ctx.root, CMD, parsed.json, &msg, t0))
        }
        Promoted::NoDebt => {
            let mut result = Map::new();
            result.insert("promoted".into(), Value::Bool(false));
            Some(emit_success(&ctx.root, CMD, parsed.json, &ctx.drift, &Value::Object(result), "No open fix-at group to promote.", t0))
        }
        Promoted::Failed(why) => Some(emit_error(&ctx.root, CMD, parsed.json, &format!("bee {CMD}: {why}."), t0)),
    }
}

fn run_propose(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let story = js_trim(require_flag(&parsed, "story")?).to_string();
    if story.is_empty() || char_len(&story) > BACKLOG_MAX_STORY {
        return None;
    }
    let cos = js_trim(require_flag(&parsed, "cos")?).to_string();
    if cos.is_empty() || char_len(&cos) > BACKLOG_MAX_COS {
        return None;
    }
    let feature = parsed.flags.get("feature").cloned().unwrap_or_default();

    let ctx = match preamble("backlog propose", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let draft = match read_brief_draft(&ctx.root, "backlog propose", &parsed, t0) {
        Ok(d) => d,
        Err(code) => return Some(code),
    };
    let item = match add_pbi(&ctx.root, None, &story, &cos, "proposed", Some(&feature)) {
        PbiAdd::Ok(item) => item,
        PbiAdd::Delegate => return None,
        PbiAdd::Busy(holder) => {
            return Some(emit_error(
                &ctx.root,
                "backlog propose",
                parsed.json,
                &lock_busy_message(&holder),
                t0,
            ))
        }
    };
    // Row key order: id, story, cos, feature. `item.cos || cos` — item.cos is
    // the trimmed, validated-non-empty cos, so it always wins.
    let feature_out = item.feature.clone().unwrap_or_else(|| "—".to_string());
    let mut row = Map::new();
    row.insert("id".into(), Value::String(item.id.clone()));
    row.insert("story".into(), Value::String(item.title.clone()));
    row.insert("cos".into(), Value::String(item.cos.clone()));
    row.insert("feature".into(), Value::String(feature_out.clone()));
    let warning = store_brief(&ctx.docs, &item.id, draft.as_deref(), &mut row);
    let warning = format!("{warning}{}", cos_warning(&item.cos, &mut row));
    let text = format!("Proposed {}: \"{}\" (feature: {feature_out}){warning}", item.id, item.title);
    Some(emit_success(
        &ctx.root,
        "backlog propose",
        parsed.json,
        &ctx.drift,
        &Value::Object(row),
        &text,
        t0,
    ))
}

fn run_pbi_add(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let title = require_flag(&parsed, "title")?.to_string();
    let cos = parsed.flags.get("cos").cloned().unwrap_or_default();
    let status = parsed.flags.get("status").cloned().unwrap_or_else(|| "proposed".to_string());
    let feature = parsed.flags.get("feature").cloned();
    let id = parsed.flags.get("id").cloned();

    let ctx = match preamble("backlog pbi add", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let draft = match read_brief_draft(&ctx.root, "backlog pbi add", &parsed, t0) {
        Ok(d) => d,
        Err(code) => return Some(code),
    };
    let item = match add_pbi(&ctx.root, id.as_deref(), &title, &cos, &status, feature.as_deref()) {
        PbiAdd::Ok(item) => item,
        PbiAdd::Delegate => return None,
        PbiAdd::Busy(holder) => {
            return Some(emit_error(
                &ctx.root,
                "backlog pbi add",
                parsed.json,
                &lock_busy_message(&holder),
                t0,
            ))
        }
    };
    let mut value = pbi_value(&item);
    let warning = match value.as_object_mut() {
        Some(m) => store_brief(&ctx.docs, &item.id, draft.as_deref(), m),
        None => String::new(),
    };
    let warning = match value.as_object_mut() {
        Some(m) => format!("{warning}{}", cos_warning(&item.cos, m)),
        None => warning,
    };
    let text = format!("Added PBI {}: \"{}\"{warning}", item.id, item.title);
    Some(emit_success(&ctx.root, "backlog pbi add", parsed.json, &ctx.drift, &value, &text, t0))
}

fn read_brief_draft(
    root: &Path,
    cmd: &str,
    parsed: &ParsedArgs,
    t0: Instant,
) -> Result<Option<Vec<u8>>, ExitCode> {
    let Some(path) = parsed.flags.get("brief-file") else { return Ok(None) };
    let refuse = |msg: String| emit_error(root, cmd, parsed.json, &msg, t0);
    let Ok(bytes) = std::fs::read(path) else {
        return Err(refuse(format!("{cmd}: cannot read the owner brief {path} — nothing was added")));
    };
    let defects = match std::str::from_utf8(&bytes) {
        Ok(text) => brief::validate_brief(text, &brief::brief_language(root).0),
        Err(_) => vec!["the brief is not UTF-8 text".to_string()],
    };
    if !defects.is_empty() {
        return Err(refuse(format!(
            "{cmd}: the owner brief {path} is malformed — nothing was added:\n  {}",
            defects.join("\n  ")
        )));
    }
    Ok(Some(bytes))
}

fn cos_names_something_checkable(cos: &str) -> bool {
    if cos.matches('`').count() >= 2 {
        return true;
    }
    cos.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| matches!(c, '(' | ')' | ',' | ';' | '"' | '\'' | '.'));
        let file_line = w.rsplit_once(':').is_some_and(|(f, n)| {
            !f.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && f.contains('.')
        });
        let path = w.contains('/')
            && w.rsplit('/').next().is_some_and(|name| {
                name.rsplit_once('.').is_some_and(|(stem, ext)| {
                    !stem.is_empty() && !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                })
            });
        file_line || path
    })
}

fn cos_warning(cos: &str, out: &mut Map<String, Value>) -> String {
    if cos_names_something_checkable(cos) {
        return String::new();
    }
    let msg = "cos is not checkable: it names no command, path, or state an agent can evaluate — dispatch skips an item like this";
    out.insert("cos_warning".into(), Value::String(msg.into()));
    format!("\nwarning: {msg}")
}

fn store_brief(root: &Path, id: &str, draft: Option<&[u8]>, out: &mut Map<String, Value>) -> String {
    let rel = brief::brief_rel(id);
    if let Some(bytes) = draft {
        let path = root.join(&rel);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, bytes);
    }
    let status = brief::brief_status(root, id);
    out.insert("brief".into(), Value::String(status.word().into()));
    out.insert("brief_path".into(), Value::String(rel.clone()));
    match status {
        brief::BriefStatus::Ok => String::new(),
        _ => format!(
            "\nwarning: no owner brief — write {rel} and check it with: bee backlog briefs --id {id}"
        ),
    }
}

fn brief_lines(status: &brief::BriefStatus, head: String) -> Vec<String> {
    std::iter::once(head).chain(status.defects().iter().map(|d| format!("    {d}"))).collect()
}

fn run_briefs(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let ctx = match preamble("backlog briefs", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let (result, text, ok) = match parsed.flags.get("id") {
        Some(id) => {
            let status = brief::brief_status(&ctx.docs, id);
            let rel = brief::brief_rel(id);
            let lines = brief_lines(&status, format!("{} {rel}", status.mark()));
            let value = serde_json::json!({
                "id": id,
                "status": status.word(),
                "path": rel,
                "defects": status.defects(),
            });
            (value, lines.join("\n"), matches!(status, brief::BriefStatus::Ok))
        }
        None => {
            let view = brief::owner_view(&ctx.root, &ctx.docs);
            let mut lines = Vec::new();
            if let Some(unknown) = view["unknown_language"].as_str() {
                lines.push(format!("warning: brief.language \"{unknown}\" is unknown — checked with the vi labels"));
            }
            let items = view["items"].as_array().cloned().unwrap_or_default();
            for item in &items {
                let s = |k: &str| item[k].as_str().unwrap_or("").to_string();
                let mark = match item["brief"]["status"].as_str() {
                    Some("ok") => "ok",
                    Some("missing") => "MISSING",
                    _ => "MALFORMED",
                };
                lines.push(format!("{mark} {} {} — {}", s("kind"), s("id"), s("title")));
                for d in item["brief"]["defects"].as_array().into_iter().flatten() {
                    lines.push(format!("    {}", d.as_str().unwrap_or("")));
                }
                for f in item["folded"].as_array().into_iter().flatten() {
                    lines.push(format!(
                        "  folded {} — {}",
                        f["id"].as_str().unwrap_or(""),
                        f["title"].as_str().unwrap_or("")
                    ));
                }
            }
            let problems = view["problems"].as_u64().unwrap_or(0);
            lines.push(format!("{} item(s), {problems} without a valid owner brief", items.len()));
            (view, lines.join("\n"), problems == 0)
        }
    };
    let code = emit_success(&ctx.root, "backlog briefs", parsed.json, &ctx.drift, &result, &text, t0);
    Some(if ok { code } else { ExitCode::FAILURE })
}

fn run_pbi_status(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let id_raw = require_flag(&parsed, "id")?.to_string();
    let to = require_flag(&parsed, "to")?.to_string();
    if !PBI_STATUSES.contains(&to.as_str()) {
        return None; // out-of-enum --to: Node's refusal
    }
    let feature_raw = parsed.flags.get("feature").cloned();
    let id = js_trim(&id_raw).to_string();
    if id.is_empty() {
        return None; // whitespace-only --id
    }

    let ctx = match preamble("backlog pbi status", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let fold = fold_pbis(&ctx.root);
    // CUTOVER FIX: `?` here used to hand an unknown id to Node for the refusal
    // bytes. With Node gone it fell through to the dispatcher's end-of-line,
    // which tells the caller `bee backlog pbi status` is not a command — for
    // the ordinary case of a mistyped PBI id.
    let Some(current) = fold.items.get(id.as_str()).cloned() else {
        let msg = format!(
            "bee backlog pbi status: no PBI with id {id}. \
             FIX: `bee backlog pbi list --json` lists every id and its status."
        );
        return Some(emit_error(&ctx.root, "backlog pbi status", parsed.json, &msg, t0));
    };
    let feature_trim = feature_raw
        .as_deref()
        .map(js_trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    // Event key order: ts, kind, event, id, status[, feature].
    let mut event = Map::new();
    event.insert("ts".into(), Value::String(now_iso()));
    event.insert("kind".into(), Value::String("pbi".into()));
    event.insert("event".into(), Value::String("status".into()));
    event.insert("id".into(), Value::String(id.clone()));
    event.insert("status".into(), Value::String(to.clone()));
    if let Some(f) = &feature_trim {
        event.insert("feature".into(), Value::String(f.clone()));
    }
    if append_jsonl(&backlog_jsonl_path(&ctx.root), &Value::Object(event)).is_err() {
        return None;
    }
    let merged = Pbi {
        status: to.clone(),
        feature: feature_trim.or(current.feature.clone()),
        ..current
    };
    // Text uses the RAW flag values, like the handler's template.
    let feature_suffix = match &feature_raw {
        Some(f) if !f.is_empty() => format!(" (feature: {f})"),
        _ => String::new(),
    };
    let text = format!("PBI {id_raw} -> {to}{feature_suffix}");
    Some(emit_success(
        &ctx.root,
        "backlog pbi status",
        parsed.json,
        &ctx.drift,
        &pbi_value(&merged),
        &text,
        t0,
    ))
}

fn run_pbi_amend(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let id_raw = require_flag(&parsed, "id")?.to_string();
    let title = parsed.flags.get("title").cloned();
    let cos = parsed.flags.get("cos").cloned();
    let title_trim = title.as_deref().map(js_trim).filter(|s| !s.is_empty()).map(str::to_string);
    let cos_trim = cos.as_deref().map(js_trim).filter(|s| !s.is_empty()).map(str::to_string);
    if title_trim.is_none() && cos_trim.is_none() {
        return None; // "at least one of --title or --cos is required."
    }
    let id = js_trim(&id_raw).to_string();
    if id.is_empty() {
        return None;
    }

    let ctx = match preamble("backlog pbi amend", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let fold = fold_pbis(&ctx.root);
    // CUTOVER FIX: see run_pbi_status — an unknown id is this verb's error,
    // not evidence that the verb is missing.
    let Some(current) = fold.items.get(id.as_str()).cloned() else {
        let msg = format!(
            "bee backlog pbi amend: no PBI with id {id}. \
             FIX: `bee backlog pbi list --json` lists every id and its status."
        );
        return Some(emit_error(&ctx.root, "backlog pbi amend", parsed.json, &msg, t0));
    };
    // Event key order: ts, kind, event, id[, title][, cos].
    let mut event = Map::new();
    event.insert("ts".into(), Value::String(now_iso()));
    event.insert("kind".into(), Value::String("pbi".into()));
    event.insert("event".into(), Value::String("amend".into()));
    event.insert("id".into(), Value::String(id.clone()));
    if let Some(t) = &title_trim {
        event.insert("title".into(), Value::String(t.clone()));
    }
    if let Some(c) = &cos_trim {
        event.insert("cos".into(), Value::String(c.clone()));
    }
    if append_jsonl(&backlog_jsonl_path(&ctx.root), &Value::Object(event)).is_err() {
        return None;
    }
    let merged = Pbi {
        title: title_trim.unwrap_or_else(|| current.title.clone()),
        cos: cos_trim.unwrap_or_else(|| current.cos.clone()),
        ..current
    };
    let text = format!("Amended PBI {id_raw}");
    Some(emit_success(
        &ctx.root,
        "backlog pbi amend",
        parsed.json,
        &ctx.drift,
        &pbi_value(&merged),
        &text,
        t0,
    ))
}

fn run_pbi_list(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let status = parsed.flags.get("status").cloned();
    if let Some(s) = &status {
        // '' is falsy in listPbis (filter disabled); a non-empty out-of-enum
        // value is Node's refusal.
        if !s.is_empty() && !PBI_STATUSES.contains(&s.as_str()) {
            return None;
        }
    }
    let ctx = match preamble("backlog pbi list", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let fold = fold_pbis(&ctx.root);
    let mut list: Vec<&Pbi> = fold.order.iter().map(|id| &fold.items[id]).collect();
    if let Some(s) = &status
        && !s.is_empty() {
            list.retain(|item| &item.status == s);
        }
    list.sort_by(|a, b| a.id.cmp(&b.id));
    let text = if list.is_empty() {
        "No PBIs.".to_string()
    } else {
        list.iter()
            .map(|item| format!("{} [{}] {}", item.id, item.status, item.title))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let result = Value::Array(list.iter().map(|p| pbi_value(p)).collect());
    Some(emit_success(
        &ctx.root,
        "backlog pbi list",
        parsed.json,
        &ctx.drift,
        &result,
        &text,
        t0,
    ))
}

// ═══════════════════════════════════════════════════════════════════════════
// backlog rank / badges / render
// ═══════════════════════════════════════════════════════════════════════════

// ─── String.prototype.localeCompare(b) — non-numeric arm ───────────────────
//
// provenance: re-derived from verbs/cells.rs `natural_cmp`/`primary_cmp`/
// `tertiary_case_cmp` and verbs/status_full.rs `locale_cmp(a, b, false)`
// (both private to their modules; verbs/decisions.rs carries the same
// re-derivation for the decisions index). computeBacklogRenderContent's
// tiebreak is `a.id.localeCompare(b.id)` — default locale, no options.
//
// The model: whitespace < punctuation < digits < letters, ICU's
// '_' < '-' < '.' inside punctuation, letters case-insensitive at primary
// strength, first case difference (lowercase first) as the tertiary
// tiebreak, shorter-prefix first. This is what makes `p-4ae119b0` sort
// BEFORE `P40` (primary 'p' == 'P', then punctuation '-' < digit '4') where
// plain byte order would put `P40` first — which is why `pbi list`'s plain
// byte-order sort (`a.id.cmp(&b.id)`) is not interchangeable with this
// locale-aware sort. `locale_cmp_agrees_with_the_calibrated_probes` asserts
// agreement with the same measured V8/ICU probe vectors.
fn locale_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let n = av.len().min(bv.len());
    for k in 0..n {
        let ord = lc_primary_key(av[k]).cmp(&lc_primary_key(bv[k]));
        if ord != Ordering::Equal {
            return ord;
        }
    }
    let ord = av.len().cmp(&bv.len());
    if ord != Ordering::Equal {
        return ord;
    }
    for k in 0..n {
        let (x, y) = (av[k], bv[k]);
        if x != y && x.is_alphabetic() && y.is_alphabetic() {
            let (lx, ly) = (x.is_lowercase(), y.is_lowercase());
            if lx != ly {
                return if lx { Ordering::Less } else { Ordering::Greater };
            }
        }
    }
    Ordering::Equal
}

fn lc_primary_key(c: char) -> (u8, u32) {
    if c.is_whitespace() {
        return (0, c as u32);
    }
    match c {
        '_' => (1, 0),
        '-' => (1, 1),
        ',' => (1, 2),
        ';' => (1, 3),
        ':' => (1, 4),
        '!' => (1, 5),
        '?' => (1, 6),
        '.' => (1, 7),
        _ if c.is_ascii_digit() => (2, c as u32 - '0' as u32),
        _ if c.is_alphabetic() => (3, c.to_lowercase().next().unwrap_or(c) as u32),
        _ => (1, 100 + c as u32),
    }
}

/// PBI_RANK_WEIGHT / PBI_RANK_UNKNOWN_WEIGHT (lib/backlog.mjs).
fn pbi_rank_weight(status: &str) -> i32 {
    match status {
        "in-flight" => 0,
        "proposed" => 1,
        "parked" => 2,
        "done" => 3,
        "declined" => 4,
        _ => 5,
    }
}

fn backlog_md_path(product_root: &Path) -> PathBuf {
    product_root.join("docs").join("backlog.md")
}

// ─── computeBacklogRenderContent / renderBacklogPbiView ───────────────────

const BACKLOG_RENDER_HEADER: &str = concat!(
    "<!--\n",
    "GENERATED FILE — do not hand-edit.\n",
    "Rendered by `bee backlog render` from event-sourced PBI records in .bee/backlog.jsonl (backlog-unification D1/D3).\n",
    "Regenerate: `bee backlog render --write`. Check freshness: `bee backlog render --check`.\n",
    "Deterministic: byte-identical for the same backlog.jsonl contents — status-grouped, id-sorted entries, LF endings,\n",
    "never a generation timestamp or any other wall-clock value.\n",
    "-->",
);

/// escapeCell: newlines flattened to a space, pipes escaped, then trimmed.
/// `String(value || '')` — an empty string stays empty.
fn escape_cell(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => {
                chars.next();
                out.push(' ');
            }
            '\n' => out.push(' '),
            '|' => out.push_str("\\|"),
            other => out.push(other),
        }
    }
    js_trim(&out).to_string()
}

/// computeBacklogRenderContent.
fn compute_backlog_render_content(root: &Path) -> Option<String> {
    let fold = fold_pbis(root);
    let mut all: Vec<&Pbi> = fold.order.iter().map(|id| &fold.items[id]).collect();
    // JS sort is stable (ES2019+), so a stable sort_by reproduces it exactly.
    all.sort_by(|a, b| {
        pbi_rank_weight(&a.status)
            .cmp(&pbi_rank_weight(&b.status))
            .then_with(|| locale_cmp(&a.id, &b.id))
    });
    let collapsed_status = |s: &str| s == "done" || s == "declined";

    let mut lines: Vec<String> = vec![
        "# Product Backlog".into(),
        String::new(),
        BACKLOG_RENDER_HEADER.into(),
        String::new(),
        "| ID | Story | CoS | Status | Feature |".into(),
        "|----|-------|-----|--------|---------|".into(),
    ];
    for item in all.iter().filter(|p| !collapsed_status(&p.status)) {
        lines.push(format!(
            "| {} | {} | {} | {} | {} |",
            escape_cell(&item.id),
            escape_cell(&item.title),
            escape_cell(&item.cos),
            item.status,
            // `item.feature || '—'` — an empty/absent feature falls back.
            escape_cell(item.feature.as_deref().filter(|f| !f.is_empty()).unwrap_or("—")),
        ));
    }
    let collapsed: Vec<&&Pbi> = all.iter().filter(|p| collapsed_status(&p.status)).collect();
    if !collapsed.is_empty() {
        lines.push(String::new());
        lines.push("## Done / Declined".into());
        lines.push(String::new());
        for item in collapsed {
            lines.push(format!(
                "- [{}] {} — {}",
                escape_cell(&item.id),
                escape_cell(&item.title),
                item.status
            ));
        }
    }
    Some(format!("{}\n", lines.join("\n")))
}

/// renderBacklogPbiView(root, {write}) -> (changed, content).
fn render_backlog_pbi_view(product_root: &Path, root: &Path, write: bool) -> Option<(bool, String)> {
    let content = compute_backlog_render_content(root)?;
    let file = backlog_md_path(product_root);
    let existing = std::fs::read(&file)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned());
    let changed = existing.as_deref() != Some(content.as_str());
    if write {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).ok()?;
        }
        std::fs::write(&file, &content).ok()?;
    }
    Some((changed, content))
}

// ─── walkBacklogIdRows / rankBacklog ──────────────────────────────────────

const RANK_UNKNOWN_WEIGHT: i32 = 2;

fn rank_weight(token: &str) -> i32 {
    match token {
        "in-flight" => 0,
        "proposed" => 1,
        "done" => 3,
        _ => RANK_UNKNOWN_WEIGHT,
    }
}

struct RankRow {
    id: String,
    weight: i32,
    position: usize,
}

/// walkBacklogIdRows — the single docs/backlog.md data-row parse. None when
/// the file is absent or has no parseable table.
fn walk_backlog_id_rows(product_root: &Path) -> Option<Vec<RankRow>> {
    let bytes = std::fs::read(backlog_md_path(product_root)).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let lines: Vec<&str> = text
        .split('\n')
        .map(|seg| seg.strip_suffix('\r').unwrap_or(seg))
        .collect();
    let mut status_index: isize = -1;
    let mut separator_line: isize = -1;
    let mut rows: Vec<RankRow> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.contains('|') {
            // A non-table line after the table body ends the block.
            if separator_line != -1 && !rows.is_empty() {
                break;
            }
            continue;
        }
        let cells = split_row(line);
        if status_index == -1 {
            if let Some(idx) = cells.iter().position(|c| normalize_status(c) == "status") {
                status_index = idx as isize;
            }
            continue;
        }
        if separator_line == -1 {
            separator_line = i as isize; // the |---| row right after the header
            continue;
        }
        let token = if cells.len() as isize > status_index {
            normalize_status(&cells[status_index as usize])
        } else {
            String::new()
        };
        let id = match cells.first() {
            Some(c) if !c.is_empty() => {
                let stripped: String =
                    c.chars().filter(|ch| !matches!(ch, '*' | '`' | '_')).collect();
                js_trim(&stripped).to_string()
            }
            _ => String::new(),
        };
        let position = rows.len();
        rows.push(RankRow { id, weight: rank_weight(&token), position });
    }
    if status_index == -1 || separator_line == -1 || rows.is_empty() {
        return None;
    }
    Some(rows)
}

// ─── featureBacklogRank (fsh-11 D2 cross-lane ordering) ───────────────────
// The OPPOSITE lookup from rankBacklog above: "where does feature X rank",
// keyed by the Feature column (or, fold-first, by the PBI's own `feature`)
// rather than by row id. `cells claim-next`'s cross-lane pool is the only
// caller — hence pub(crate).

/// lib/backlog.mjs featureBacklogRank. `None` = delegate (an unresolvable
/// product_root — an unparseable backlog.jsonl line is skipped, not
/// delegated).
pub(crate) fn feature_backlog_rank(root: &Path) -> Option<HashMap<String, usize>> {
    let fold = fold_pbis(root);
    if fold.has_events {
        // `[...folded.items.values()]` — JS Map value order is insertion order.
        let mut rows: Vec<(Option<&str>, i32, &str)> = Vec::with_capacity(fold.order.len());
        for id in &fold.order {
            let item = fold.items.get(id)?;
            rows.push((
                item.feature.as_deref(),
                pbi_rank_weight(&item.status),
                item.id.as_str(),
            ));
        }
        // `a.weight - b.weight || a.id.localeCompare(b.id)` — stable, like V8's.
        rows.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| locale_cmp(a.2, b.2)));
        let mut map: HashMap<String, usize> = HashMap::new();
        for (rank, row) in rows.iter().enumerate() {
            if let Some(feature) = row.0 {
                map.entry(feature.to_string()).or_insert(rank);
            }
        }
        return Some(map);
    }

    // Legacy pre-migration branch: the docs/backlog.md table's Feature column.
    let product_root = resolve_product_root(root)?;
    let bytes = match std::fs::read(backlog_md_path(&product_root)) {
        Ok(b) => b,
        Err(_) => return Some(HashMap::new()), // readFileSync threw → new Map()
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let lines: Vec<&str> = text
        .split('\n')
        .map(|seg| seg.strip_suffix('\r').unwrap_or(seg))
        .collect();
    let mut status_index: isize = -1;
    let mut feature_index: isize = -1;
    let mut separator_line: isize = -1;
    // (feature, weight, position)
    let mut rows: Vec<(Option<String>, i32, usize)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !line.contains('|') {
            if separator_line != -1 && !rows.is_empty() {
                break;
            }
            continue;
        }
        let cells = split_row(line);
        if status_index == -1 {
            if let Some(idx) = cells.iter().position(|c| normalize_status(c) == "status") {
                status_index = idx as isize;
                feature_index = cells
                    .iter()
                    .position(|c| normalize_status(c) == "feature")
                    .map(|p| p as isize)
                    .unwrap_or(-1);
            }
            continue;
        }
        if separator_line == -1 {
            separator_line = i as isize; // the |---| row right after the header
            continue;
        }
        let token = if cells.len() as isize > status_index {
            normalize_status(&cells[status_index as usize])
        } else {
            String::new()
        };
        let raw_feature = if feature_index != -1 && cells.len() as isize > feature_index {
            cells[feature_index as usize].as_str()
        } else {
            ""
        };
        // `.replace(/[*`_]/g, '').trim()` — markup stripped, then trimmed.
        let stripped: String = raw_feature
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '_'))
            .collect();
        let feature = js_trim(&stripped).to_string();
        let position = rows.len();
        let feature = if !feature.is_empty() && feature != "\u{2014}" && feature != "-" {
            Some(feature)
        } else {
            None
        };
        rows.push((feature, rank_weight(&token), position));
    }
    if status_index == -1 || feature_index == -1 || separator_line == -1 || rows.is_empty() {
        return Some(HashMap::new());
    }
    let mut ranked: Vec<&(Option<String>, i32, usize)> = rows.iter().collect();
    ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));
    let mut map: HashMap<String, usize> = HashMap::new();
    for (rank, row) in ranked.iter().enumerate() {
        if let Some(feature) = &row.0 {
            map.entry(feature.clone()).or_insert(rank);
        }
    }
    Some(map)
}

/// rankBacklog(root, {write:false}) — read-only: handleBacklogRank refuses
/// --write outright, so the write arm is never reached from the CLI.
fn rank_backlog(product_root: &Path) -> Option<(bool, Vec<String>)> {
    let rows = walk_backlog_id_rows(product_root)?;
    let mut ranked: Vec<&RankRow> = rows.iter().collect();
    ranked.sort_by(|a, b| a.weight.cmp(&b.weight).then_with(|| a.position.cmp(&b.position)));
    // `ranked.some((row, i) => row !== rows[i])` — reference inequality, i.e.
    // any row that moved out of its original slot.
    let changed = ranked.iter().enumerate().any(|(i, r)| r.position != i);
    Some((changed, ranked.iter().map(|r| r.id.clone()).collect()))
}

// ─── renderBacklogBadges / updateReadmeBadges ─────────────────────────────

const BADGE_MARKER_START: &str = "<!-- BEE:BACKLOG-BADGES:START -->";
const BADGE_MARKER_END: &str = "<!-- BEE:BACKLOG-BADGES:END -->";

fn badge_color(status: &str) -> &'static str {
    match status {
        "done" => "brightgreen",
        "in-flight" => "blue",
        "proposed" => "lightgrey",
        "parked" => "yellow",
        "declined" => "red",
        _ => "",
    }
}

/// shieldsEscape: '-' doubles, '_' doubles, space becomes '%20'.
fn shields_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '-' => out.push_str("--"),
            '_' => out.push_str("__"),
            ' ' => out.push_str("%20"),
            other => out.push(other),
        }
    }
    out
}

/// renderBacklogBadges — fold-first status set, counts from
/// readBacklogCounts. Ok(None) = Node's null (no counts at all).
fn render_backlog_badges(root: &Path, product_root: &Path) -> Option<Option<String>> {
    let fold = fold_pbis(root);
    let counts = if fold.has_events {
        folded_counts(&fold)
    } else {
        match legacy_counts(product_root) {
            None => return Some(None),
            Some(c) => c,
        }
    };
    let statuses: &[&str] = if fold.has_events { &PBI_STATUSES } else { &BACKLOG_STATUSES };
    let badges: Vec<String> = statuses
        .iter()
        .rev() // done first — the headline number
        .map(|status| {
            let label = shields_escape(&format!("backlog {status}"));
            // `counts[key] || 0` — a 0 count still renders as 0.
            let value = counts
                .get(&token_key(status))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            format!(
                "![backlog {status}](https://img.shields.io/badge/{label}-{}-{})",
                jsjson::js_to_string(&Value::from(value)),
                badge_color(status)
            )
        })
        .collect();
    Some(Some(badges.join(" ")))
}

/// updateReadmeBadges(root, {write}) -> Node's {changed, badges} | null.
fn update_readme_badges(
    root: &Path,
    product_root: &Path,
    write: bool,
) -> Option<Option<(bool, String)>> {
    let Some(badges) = render_backlog_badges(root, product_root)? else {
        return Some(None);
    };
    let file = product_root.join("README.md");
    let Ok(bytes) = std::fs::read(&file) else {
        return Some(None);
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let block = format!("{BADGE_MARKER_START}\n{badges}\n{BADGE_MARKER_END}");
    let next = if text.contains(BADGE_MARKER_START) && text.contains(BADGE_MARKER_END) {
        // `text.replace(/START[\s\S]*?END/)` — FIRST start marker, then the
        // nearest following end marker (non-greedy), replaced once.
        let s = text.find(BADGE_MARKER_START)?;
        let after = s + BADGE_MARKER_START.len();
        let Some(rel_e) = text[after..].find(BADGE_MARKER_END) else {
            // START present but no END after it: the JS regex finds no match,
            // so `replace` is a no-op.
            return Some(Some((false, badges)));
        };
        let e = after + rel_e + BADGE_MARKER_END.len();
        format!("{}{}{}", &text[..s], block, &text[e..])
    } else {
        // No markers yet: place the block right under the first heading line.
        let mut lines: Vec<String> = text
            .split('\n')
            .map(|seg| seg.strip_suffix('\r').unwrap_or(seg).to_string())
            .collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with('#'))
            .map(|i| i + 1)
            .unwrap_or(0);
        lines.splice(at..at, [String::new(), block]);
        lines.join("\n")
    };
    let changed = next != text;
    if write && changed {
        std::fs::write(&file, &next).ok()?;
    }
    Some(Some((changed, badges)))
}

// ─── routing for the three boolean-flag verbs ─────────────────────────────

/// parseFlags for a verb whose only flags are FLAG_ALONE_BOOLEANS members
/// (`--write`, `--check`) plus `--json`. Returns each flag's `=== true`
/// reading. `--x=true`/`--x=false` pass validate() but are NOT `true`;
/// any other `=value` is validate()'s refusal (delegate), and so is any
/// unknown flag or non-flag token.
fn parse_bool_shape(tokens: &[OsString], bool_flags: &[&str]) -> Option<(HashMap<String, bool>, bool, bool)> {
    let toks: Vec<&str> = tokens.iter().map(|t| t.to_str()).collect::<Option<_>>()?;
    let pre_json = toks.iter().any(|t| *t == "--json" || t.starts_with("--json="));
    let mut out: HashMap<String, bool> = HashMap::new();
    let mut json = false;
    for tok in &toks {
        if !tok.starts_with("--") {
            return None;
        }
        let body = &tok[2..];
        let (name, eq_val) = match body.find('=') {
            Some(p) => (&body[..p], Some(&body[p + 1..])),
            None => (body, None),
        };
        if name == "json" {
            if eq_val.is_some() {
                return None;
            }
            json = true;
            continue;
        }
        if !bool_flags.contains(&name) {
            return None;
        }
        match eq_val {
            None => {
                out.insert(name.to_string(), true);
            }
            Some("true") | Some("false") => {
                out.insert(name.to_string(), false); // present, but !== true
            }
            Some(_) => return None, // validate() refuses
        }
    }
    Some((out, json, pre_json))
}

fn run_rank(tokens: &[OsString], t0: Instant) -> Option<ExitCode> {
    let (flags, json, pre_json) = parse_bool_shape(tokens, &["write"])?;
    let ctx = match preamble("backlog rank", pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    if *flags.get("write").unwrap_or(&false) {
        // Deterministic retirement refusal — no store read, no lock.
        return Some(emit_error(
            &ctx.root,
            "backlog rank",
            json,
            "backlog rank --write is retired — \"bee backlog render --write\" now owns the generated docs/backlog.md view.",
            t0,
        ));
    }
    let product_root = resolve_product_root(&ctx.root)?;
    let (result, text) = match rank_backlog(&product_root) {
        None => (Value::Null, "No parseable backlog table in docs/backlog.md.".to_string()),
        Some((changed, order)) => {
            let verb = if changed { "Would reorder to" } else { "Already ordered" };
            let suffix = if changed {
                " (\"rank --write\" is retired — run \"bee backlog render --write\" instead)"
            } else {
                ""
            };
            let text = format!("{verb}: {}{suffix}", order.join(", "));
            let mut m = Map::new();
            m.insert("changed".into(), Value::Bool(changed));
            m.insert(
                "order".into(),
                Value::Array(order.into_iter().map(Value::String).collect()),
            );
            (Value::Object(m), text)
        }
    };
    Some(emit_success(&ctx.root, "backlog rank", json, &ctx.drift, &result, &text, t0))
}

fn run_badges(tokens: &[OsString], t0: Instant) -> Option<ExitCode> {
    let (flags, json, pre_json) = parse_bool_shape(tokens, &["write"])?;
    let write = *flags.get("write").unwrap_or(&false);
    let ctx = match preamble("backlog badges", pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let product_root = resolve_product_root(&ctx.root)?;
    let (result, text) = match update_readme_badges(&ctx.root, &product_root, write)? {
        None => (
            Value::Null,
            "README.md or docs/backlog.md missing — nothing to badge.".to_string(),
        ),
        Some((changed, badges)) => {
            let verb = if write {
                if changed { "README badges refreshed" } else { "README badges already current" }
            } else if changed {
                "README badges stale (re-run with --write to apply)"
            } else {
                "README badges already current"
            };
            let text = format!("{verb}: {badges}");
            let mut m = Map::new();
            m.insert("changed".into(), Value::Bool(changed));
            m.insert("badges".into(), Value::String(badges));
            (Value::Object(m), text)
        }
    };
    Some(emit_success(&ctx.root, "backlog badges", json, &ctx.drift, &result, &text, t0))
}

fn run_render(tokens: &[OsString], t0: Instant) -> Option<ExitCode> {
    let (flags, json, pre_json) = parse_bool_shape(tokens, &["write", "check"])?;
    let write = *flags.get("write").unwrap_or(&false);
    let check = *flags.get("check").unwrap_or(&false);
    let ctx = match preamble("backlog render", pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let product_root = resolve_product_root(&ctx.root)?;
    let (changed, content) = render_backlog_pbi_view(&product_root, &ctx.root, write)?;
    if check && changed {
        // Deterministic drift refusal (fixed wording, no V8 text).
        return Some(emit_error(
            &ctx.root,
            "backlog render",
            json,
            "backlog render --check: docs/backlog.md is stale. FIX: run \"bee backlog render --write\" to refresh it.",
            t0,
        ));
    }
    let verb = if write {
        if changed { "Rendered" } else { "Already current" }
    } else if check {
        if changed { "STALE" } else { "Current" }
    } else if changed {
        "Would render (re-run with --write to apply)"
    } else {
        "Already current"
    };
    let mut m = Map::new();
    m.insert("changed".into(), Value::Bool(changed));
    m.insert("content".into(), Value::String(content));
    Some(emit_success(
        &ctx.root,
        "backlog render",
        json,
        &ctx.drift,
        &Value::Object(m),
        &format!("{verb}: docs/backlog.md"),
        t0,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_backlog(root: &Path, lines: &str) {
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(backlog_jsonl_path(root), lines).unwrap();
    }

    fn git(cwd: &Path, args: &[&str]) {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git must be on PATH for the worktree fixtures");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn granted_worktree_fixture(tmp: &Path) -> (PathBuf, PathBuf) {
        let tmp = dunce::canonicalize(tmp).unwrap_or_else(|_| tmp.to_path_buf());
        let main = tmp.join("main");
        std::fs::create_dir_all(main.join(".bee")).unwrap();
        std::fs::write(main.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        std::fs::write(main.join("f.txt"), "x").unwrap();
        git(&main, &["init", "-q", "-b", "main", "."]);
        git(&main, &["config", "user.email", "a@b.c"]);
        git(&main, &["config", "user.name", "t"]);
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-qm", "init"]);
        let wt = tmp.join("wt-a");
        git(&main, &["worktree", "add", "-q", wt.to_str().unwrap(), "-b", "wt/a"]);
        std::fs::create_dir_all(main.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            main.join(".bee").join("runtime").join("worktree-grants.json"),
            "{\"wt-a\": true}\n",
        )
        .unwrap();
        std::fs::create_dir_all(wt.join(".bee")).unwrap();
        std::fs::write(wt.join(".bee").join("onboarding.json"), "{}\n").unwrap();
        (main, wt)
    }

    #[test]
    fn backlog_resolves_the_main_checkouts_store_from_a_granted_worktree() {
        let tmp = tempfile::tempdir().unwrap();
        let (main, wt) = granted_worktree_fixture(tmp.path());

        let ctx = match preamble_at(&wt, "backlog pbi add", false, Instant::now()) {
            Ok(Some(c)) => c,
            _ => panic!("backlog must resolve a store root from a granted worktree"),
        };
        assert_eq!(
            dunce::canonicalize(&ctx.root).unwrap(),
            dunce::canonicalize(&main).unwrap(),
            "a granted worktree uses the control root's backlog store"
        );
        assert_eq!(backlog_jsonl_path(&ctx.root), main.join(".bee").join("backlog.jsonl"));

        let ordinary = match preamble_at(&main, "backlog pbi add", false, Instant::now()) {
            Ok(Some(c)) => c,
            _ => panic!("an ordinary checkout must resolve a store root"),
        };
        assert_eq!(
            dunce::canonicalize(&ordinary.root).unwrap(),
            dunce::canonicalize(&main).unwrap()
        );
    }

    // ── the shared finding-row surface (mistake-fix-at D2) ────────────────

    /// TRUTH: the lifted builder writes the SAME seven keys in the same
    /// order `bee backlog add` always wrote — the order the feedback digest
    /// and `bee backlog findings` read.
    #[test]
    fn backlog_finding_row_keeps_the_seven_keys_in_order() {
        let row = backlog_finding_row("finding", "t", "d", "P3", "fix-at:check", "demo");
        let keys: Vec<&str> = row.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["ts", "type", "title", "detail", "severity", "layer", "feature"]);
        assert_eq!(row["type"].as_str(), Some("finding"));
        assert_eq!(row["title"].as_str(), Some("t"));
        assert_eq!(row["detail"].as_str(), Some("d"));
        assert_eq!(row["severity"].as_str(), Some("P3"));
        assert_eq!(row["layer"].as_str(), Some("fix-at:check"));
        assert_eq!(row["feature"].as_str(), Some("demo"));
        assert!(row["ts"].as_str().is_some_and(|t| !t.is_empty()));
    }

    /// TRUTH: the dedupe answers on feature, layer and title — all three,
    /// exactly, and nothing else. A row differing in any one of them is a
    /// different mistake; a row differing only in `detail`, `severity` or
    /// `ts` is the same one and is never filed twice.
    #[test]
    fn backlog_finding_exists_matches_exactly_and_only_on_the_three_fields() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_backlog(
            root,
            r#"{"ts":"2026-01-01T00:00:00.000Z","type":"finding","title":"wrote before reserving","detail":"reserve first","severity":"P1","layer":"fix-at:check","feature":"demo"}"#,
        );

        // The three fields match, and neither the different severity nor the
        // different detail nor the ts makes it another row.
        assert!(backlog_finding_exists(root, "demo", "fix-at:check", "wrote before reserving"));
        // Each of the three alone is enough to make it a different row.
        assert!(!backlog_finding_exists(root, "other", "fix-at:check", "wrote before reserving"));
        assert!(!backlog_finding_exists(
            root,
            "demo",
            "fix-at:architecture",
            "wrote before reserving"
        ));
        assert!(!backlog_finding_exists(root, "demo", "fix-at:check", "wrote before reserving."));

        // A pbi row carrying the same three fields is never a finding row.
        write_backlog(
            root,
            r#"{"ts":"t","kind":"pbi","event":"add","id":"p-1","title":"wrote before reserving","feature":"demo","layer":"fix-at:check"}"#,
        );
        assert!(!backlog_finding_exists(root, "demo", "fix-at:check", "wrote before reserving"));

        // A store with no backlog file at all answers no, never panics.
        let empty = tempfile::tempdir().unwrap();
        assert!(!backlog_finding_exists(empty.path(), "demo", "fix-at:check", "x"));
    }

    // ── rank / badges / render ─────────────────────────────────────────────

    /// Same calibrated V8/ICU probe vectors verbs/cells.rs and
    /// verbs/status_full.rs were pinned against — this file's re-derived
    /// `locale_cmp` must answer them identically.
    #[test]
    fn locale_cmp_agrees_with_the_calibrated_probes() {
        use std::cmp::Ordering::*;
        let probes: &[(&str, &str, std::cmp::Ordering)] = &[
            ("a b", "a_b", Less),
            ("a_b", "a-b", Less), // ICU '_' < '-'
            ("a-b", "a.b", Less), // ICU '-' < '.'
            ("a.b", "a0b", Less),
            ("a0b", "aab", Less),
            ("x10", "x9", Less),  // non-numeric: '1' < '9'
            ("x09", "x10", Less),
            ("P1", "P10", Less),  // prefix first
            ("Ab", "aC", Less),   // case is a deferred tertiary
            ("zed", "Zed", Less), // lowercase first on a primary tie
            ("ab", "ab", Equal),
            // The case byte order gets wrong: punctuation beats a digit even
            // when the byte value says otherwise.
            ("p-4ae119b0", "P40", Less),
            ("p-727e9529", "P43", Less),
        ];
        for (a, b, want) in probes {
            assert_eq!(locale_cmp(a, b), *want, "locale_cmp({a:?}, {b:?})");
            assert_eq!(locale_cmp(b, a), want.reverse(), "reverse({a:?}, {b:?})");
        }
        // The real repo's in-flight group, byte-diffed against Node.
        let mut ids = vec!["P40", "P76", "p-727e9529", "P43", "p-4ae119b0", "P69"];
        ids.sort_by(|a, b| locale_cmp(a, b));
        assert_eq!(
            ids,
            vec!["p-4ae119b0", "p-727e9529", "P40", "P43", "P69", "P76"]
        );
    }

    #[test]
    fn escape_cell_flattens_newlines_and_escapes_pipes() {
        assert_eq!(escape_cell("  a | b  "), "a \\| b");
        assert_eq!(escape_cell("one\r\ntwo\nthree"), "one two three");
        assert_eq!(escape_cell(""), "");
        assert_eq!(escape_cell("\n  x  \n"), "x");
        assert_eq!(shields_escape("backlog in-flight"), "backlog%20in--flight");
        assert_eq!(shields_escape("a_b"), "a__b");
    }

    #[test]
    fn render_content_groups_by_weight_then_collated_id() {
        let tmp = tempfile::tempdir().unwrap();
        write_backlog(
            tmp.path(),
            concat!(
                r#"{"kind":"pbi","event":"add","id":"P40","title":"forty","status":"in-flight"}"#, "\n",
                r#"{"kind":"pbi","event":"add","id":"p-727e9529","title":"port","status":"in-flight"}"#, "\n",
                r#"{"kind":"pbi","event":"add","id":"P9","title":"nine","status":"proposed","cos":"a|b"}"#, "\n",
                r#"{"kind":"pbi","event":"add","id":"P10","title":"ten\nlines","status":"done"}"#, "\n",
                r#"{"kind":"pbi","event":"add","id":"p-00ff11aa","title":"dec","status":"declined"}"#, "\n",
                r#"{"kind":"pbi","event":"add","id":"P2","title":"two","status":"parked","feature":"f x"}"#, "\n",
            ),
        );
        let content = compute_backlog_render_content(tmp.path()).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        // in-flight (ICU: p-… before P40), proposed, parked; done/declined
        // collapse below.
        assert_eq!(lines[10], "| ID | Story | CoS | Status | Feature |");
        assert_eq!(lines[12], "| p-727e9529 | port |  | in-flight | — |");
        assert_eq!(lines[13], "| P40 | forty |  | in-flight | — |");
        assert_eq!(lines[14], "| P9 | nine | a\\|b | proposed | — |");
        assert_eq!(lines[15], "| P2 | two |  | parked | f x |");
        assert_eq!(lines[17], "## Done / Declined");
        assert_eq!(lines[19], "- [P10] ten lines — done");
        assert_eq!(lines[20], "- [p-00ff11aa] dec — declined");
        assert!(content.ends_with('\n'));

        // An empty store still renders the stable shell.
        let empty = tempfile::tempdir().unwrap();
        write_backlog(empty.path(), "");
        let shell = compute_backlog_render_content(empty.path()).unwrap();
        assert!(shell.ends_with("|----|-------|-----|--------|---------|\n"));

        // An id outside the calibrated alphabet renders too — the guard that
        // used to delegate on it is retired; the sort just runs.
        let exotic = tempfile::tempdir().unwrap();
        write_backlog(
            exotic.path(),
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p→x\",\"title\":\"t\"}\n",
        );
        let exotic_content = compute_backlog_render_content(exotic.path()).unwrap();
        let exotic_lines: Vec<&str> = exotic_content.lines().collect();
        assert_eq!(exotic_lines[10], "| ID | Story | CoS | Status | Feature |");
        assert_eq!(exotic_lines[12], "| p→x | t |  | proposed | — |");
        assert!(exotic_content.ends_with('\n'));
    }

    #[test]
    fn rank_walks_the_legacy_table_and_reports_order() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path().join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(
            docs.join("backlog.md"),
            [
                "# Backlog",
                "",
                "| ID | Story | Status |",
                "|----|-------|--------|",
                "| P3 | third | done |",
                "| `P1` | first | **proposed** |",
                "| P10 | tenth | in-flight |",
                "| P2 | second | weird |",
                "| | blank | proposed |",
                "",
                "prose ends the block",
                "| X | outside | done |",
            ]
            .join("\n"),
        )
        .unwrap();
        let (changed, order) = rank_backlog(tmp.path()).unwrap();
        assert!(changed);
        // in-flight(0) < proposed(1) < unknown(2) < done(3); stable within.
        assert_eq!(order, vec!["P10", "P1", "", "P2", "P3"]);
        // Markup stripped from the ID cell; the post-prose row never joins.
        assert!(!order.contains(&"X".to_string()));

        // Already-ranked table reports no change.
        std::fs::write(
            docs.join("backlog.md"),
            "| ID | Status |\n|----|--------|\n| A | in-flight |\n| B | done |\n",
        )
        .unwrap();
        assert_eq!(rank_backlog(tmp.path()).unwrap().0, false);

        // No table / no file -> null.
        std::fs::write(docs.join("backlog.md"), "# Just prose\n").unwrap();
        assert!(rank_backlog(tmp.path()).is_none());
        assert!(rank_backlog(&tmp.path().join("nowhere")).is_none());
    }

    #[test]
    fn badges_use_the_fold_first_status_set_and_rewrite_the_marker_block() {
        let tmp = tempfile::tempdir().unwrap();
        write_backlog(
            tmp.path(),
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-aa11bb22\",\"title\":\"t\",\"status\":\"done\"}\n",
        );
        let badges = render_backlog_badges(tmp.path(), tmp.path()).unwrap().unwrap();
        // Five PBI statuses, done first (reversed enum order).
        assert!(badges.starts_with(
            "![backlog declined](https://img.shields.io/badge/backlog%20declined-0-red)"
        ));
        assert!(badges.ends_with(
            "![backlog proposed](https://img.shields.io/badge/backlog%20proposed-0-lightgrey)"
        ));
        assert!(badges.contains("backlog%20in--flight-0-blue"));
        assert!(badges.contains("backlog%20done-1-brightgreen"));

        // No README -> Node's null.
        assert!(update_readme_badges(tmp.path(), tmp.path(), false).unwrap().is_none());

        // Markers present: the block is replaced in place.
        let readme = tmp.path().join("README.md");
        std::fs::write(
            &readme,
            format!("# T\n\n{BADGE_MARKER_START}\nOLD\n{BADGE_MARKER_END}\n\ntail\n"),
        )
        .unwrap();
        let (changed, _) = update_readme_badges(tmp.path(), tmp.path(), true).unwrap().unwrap();
        assert!(changed);
        let text = std::fs::read_to_string(&readme).unwrap();
        assert!(text.starts_with("# T\n\n<!-- BEE:BACKLOG-BADGES:START -->\n![backlog declined]"));
        assert!(text.ends_with("<!-- BEE:BACKLOG-BADGES:END -->\n\ntail\n"));
        // Idempotent.
        assert_eq!(update_readme_badges(tmp.path(), tmp.path(), true).unwrap().unwrap().0, false);

        // No markers: the block lands right under the first heading line.
        std::fs::write(&readme, "intro\n# Title\nbody\n").unwrap();
        update_readme_badges(tmp.path(), tmp.path(), true).unwrap().unwrap();
        let text = std::fs::read_to_string(&readme).unwrap();
        let lines: Vec<&str> = text.split('\n').collect();
        assert_eq!(lines[0], "intro");
        assert_eq!(lines[1], "# Title");
        assert_eq!(lines[2], "");
        assert_eq!(lines[3], BADGE_MARKER_START);
        // No heading at all: the block goes to the top.
        std::fs::write(&readme, "no heading\n").unwrap();
        update_readme_badges(tmp.path(), tmp.path(), true).unwrap().unwrap();
        assert!(std::fs::read_to_string(&readme).unwrap().starts_with("\n<!-- BEE:BACKLOG-BADGES:START -->"));
    }

    #[test]
    fn bool_shape_parser_matches_flag_alone_boolean_semantics() {
        let os = |v: &[&str]| -> Vec<OsString> { v.iter().map(OsString::from).collect() };
        let (f, json, pre) = parse_bool_shape(&os(&["--write", "--json"]), &["write"]).unwrap();
        assert_eq!(f.get("write"), Some(&true));
        assert!(json && pre);
        // `--write=true` passes validate() but is not `=== true`.
        let (f, _, _) = parse_bool_shape(&os(&["--write=true"]), &["write"]).unwrap();
        assert_eq!(f.get("write"), Some(&false));
        let (f, _, _) = parse_bool_shape(&os(&["--write=false"]), &["write"]).unwrap();
        assert_eq!(f.get("write"), Some(&false));
        // Everything Node answers itself delegates.
        assert!(parse_bool_shape(&os(&["--write=maybe"]), &["write"]).is_none());
        assert!(parse_bool_shape(&os(&["--check"]), &["write"]).is_none());
        assert!(parse_bool_shape(&os(&["stray"]), &["write"]).is_none());
        assert!(parse_bool_shape(&os(&["--json=1"]), &["write"]).is_none());
        assert!(parse_bool_shape(&os(&[]), &["write"]).unwrap().0.is_empty());
    }

    #[test]
    fn fold_applies_add_status_amend_last_event_wins() {
        let tmp = tempfile::tempdir().unwrap();
        write_backlog(
            tmp.path(),
            concat!(
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-aa11bb22\",\"title\":\"first\",\"status\":\"proposed\",\"cos\":\"c1\"}\n",
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-aa11bb22\",\"title\":\"dupe ignored\",\"status\":\"done\"}\n",
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"status\",\"id\":\"p-aa11bb22\",\"status\":\"in-flight\",\"feature\":\"f1\"}\n",
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"amend\",\"id\":\"p-aa11bb22\",\"cos\":\"c2\"}\n",
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"status\",\"id\":\"p-unknown\",\"status\":\"done\"}\n",
                "{\"ts\":\"t\",\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"\",\"title\":\"no id\"}\n",
                "{\"type\":\"friction\",\"title\":\"not a pbi\"}\n",
            ),
        );
        let fold = fold_pbis(tmp.path());
        assert!(fold.has_events);
        assert_eq!(fold.order, vec!["p-aa11bb22"]);
        let item = &fold.items["p-aa11bb22"];
        assert_eq!(item.title, "first");
        assert_eq!(item.status, "in-flight");
        assert_eq!(item.cos, "c2");
        assert_eq!(item.feature.as_deref(), Some("f1"));
        assert_eq!(
            jsjson::stringify(&pbi_value(item)),
            r#"{"id":"p-aa11bb22","title":"first","cos":"c2","status":"in-flight","feature":"f1"}"#
        );
    }

    #[test]
    fn folded_counts_shape_and_text() {
        let tmp = tempfile::tempdir().unwrap();
        write_backlog(
            tmp.path(),
            concat!(
                "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-01\",\"title\":\"a\",\"status\":\"done\"}\n",
                "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-02\",\"title\":\"b\",\"status\":\"in-flight\"}\n",
                "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-03\",\"title\":\"c\"}\n",
            ),
        );
        let fold = fold_pbis(tmp.path());
        let counts = folded_counts(&fold);
        assert_eq!(
            jsjson::stringify(&Value::Object(counts.clone())),
            r#"{"proposed":1,"inFlight":1,"parked":0,"done":1,"declined":0,"total":3}"#
        );
        assert_eq!(counts_text(&counts), "PBI: 1 done / 1 in-flight / 1 proposed (3 total)");
    }

    #[test]
    fn legacy_counts_parse_table_by_status_column() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path().join("docs");
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(
            docs.join("backlog.md"),
            concat!(
                "# Backlog\n\n",
                "| ID | Story | Status | Feature |\n",
                "|----|-------|--------|---------|\n",
                "| P1 | a | **done** | — |\n",
                "| P2 | b | in-flight | f |\n",
                "| P3 | c | proposed | f |\n",
                "| P4 | d | parked | f |\n", // not in the legacy 3-enum: uncounted
                "| bad row |\n",
            ),
        )
        .unwrap();
        let counts = legacy_counts(tmp.path()).unwrap();
        assert_eq!(
            jsjson::stringify(&Value::Object(counts.clone())),
            r#"{"proposed":1,"inFlight":1,"done":1,"total":3}"#
        );
        assert_eq!(counts_text(&counts), "PBI: 1 done / 1 in-flight / 1 proposed (3 total)");
        assert!(legacy_counts(&tmp.path().join("nope")).is_none());
    }

    #[test]
    fn whole_token_matching_is_boundary_aware() {
        let rows = |f: &str| vec![f.to_string()];
        assert!(matches_whole_token(&rows("si-1"), "si-1"));
        assert!(matches_whole_token(&rows("use SI-1 now"), "si-1")); // ci
        assert!(!matches_whole_token(&rows("si-10"), "si-1"));
        assert!(!matches_whole_token(&rows("si-1-extra"), "si-1"));
        assert!(!matches_whole_token(&rows("billing-export-v2"), "billing-export"));
        assert!(matches_whole_token(&rows("x billing-export."), "billing-export"));
    }

    #[test]
    fn finding_rows_filter_like_node() {
        use serde_json::json;
        assert!(is_finding_row(&json!({"kind":"friction","title":"t"})));
        assert!(is_finding_row(&json!({"type":"finding","title":"t"})));
        assert!(!is_finding_row(&json!({"kind":"pbi","type":"friction"})));
        assert!(!is_finding_row(&json!({"type":"proposal"})));
        assert!(!is_finding_row(&json!("nope")));
        assert!(!is_finding_row(&json!([1, 2])));
        // feature match is exact-modulo-case on the row's feature field
        let row = json!({"type":"friction","feature":"auth","title":"T","detail":"d"});
        assert!(matches_feature(&row, "auth"));
        assert!(!matches_feature(&row, "authz"));
        assert!(!matches_feature(&json!({"type":"friction"}), "auth"));
        // numeric features coerce through String(...)
        assert!(matches_feature(&json!({"type":"friction","feature":42}), "42"));
        // text terms are any-term substring over title+detail
        assert!(matches_text(&row, "big T"));
        assert!(!matches_text(&row, "zzz"));
        assert!(matches_text(&row, "")); // empty filter passes everything
    }

    #[test]
    fn token_key_camelcases_hyphens() {
        assert_eq!(token_key("in-flight"), "inFlight");
        assert_eq!(token_key("proposed"), "proposed");
        assert_eq!(token_key("done"), "done");
    }

    #[test]
    fn add_pbi_appends_event_and_respects_duplicates() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        let item = match add_pbi(tmp.path(), Some("p-fixed001"), " Title ", " cos ", "proposed", Some(" feat "))
        {
            PbiAdd::Ok(i) => i,
            _ => panic!("expected Ok"),
        };
        assert_eq!(item.id, "p-fixed001");
        assert_eq!(item.title, "Title");
        assert_eq!(item.cos, "cos");
        assert_eq!(item.feature.as_deref(), Some("feat"));
        // duplicate requested id -> Delegate (Node's refusal)
        assert!(matches!(
            add_pbi(tmp.path(), Some("p-fixed001"), "x", "", "proposed", None),
            PbiAdd::Delegate
        ));
        // generated id: p-<8hex>, lands in the fold
        let generated = match add_pbi(tmp.path(), None, "gen", "", "done", None) {
            PbiAdd::Ok(i) => i,
            _ => panic!("expected Ok"),
        };
        // generated ids stay in the `p-<8hex>` shape (id_sort_safe's old
        // predicate, inlined now that the guard is retired).
        assert_eq!(generated.id.len(), 10);
        assert!(generated.id.starts_with("p-"));
        assert!(generated.id[2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        let fold = fold_pbis(tmp.path());
        assert_eq!(fold.order.len(), 2);
        // the written event carries the frozen key order
        let raw = std::fs::read_to_string(backlog_jsonl_path(tmp.path())).unwrap();
        let first = raw.lines().next().unwrap();
        let parsed: Value = serde_json::from_str(first).unwrap();
        let keys: Vec<String> = parsed.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, vec!["ts", "kind", "event", "id", "title", "status", "cos", "feature"]);
        // validation refusals delegate
        assert!(matches!(add_pbi(tmp.path(), None, "   ", "", "proposed", None), PbiAdd::Delegate));
        assert!(matches!(add_pbi(tmp.path(), None, "t", "", "bogus", None), PbiAdd::Delegate));
    }

    #[test]
    fn lock_busy_message_matches_node() {
        use serde_json::json;
        assert_eq!(
            lock_busy_message(&Some(json!({"pid": 123, "session": "s1", "ts": "T"}))),
            "backlog-pbi store lock busy: held by pid=123 session=s1 since T"
        );
        assert_eq!(
            lock_busy_message(&Some(json!({"pid": null}))),
            "backlog-pbi store lock busy: held by pid=unknown session=unknown since unknown"
        );
        assert_eq!(lock_busy_message(&None), "backlog-pbi store lock busy: held by unknown holder");
    }

    #[test]
    fn resolve_product_root_happy_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        // no config at all -> root
        assert_eq!(resolve_product_root(root).unwrap(), root);
        // empty string -> root
        std::fs::write(root.join(".bee").join("config.json"), r#"{"product_root":""}"#).unwrap();
        assert_eq!(resolve_product_root(root).unwrap(), root);
        // existing relative dir -> resolved
        std::fs::create_dir_all(root.join("product")).unwrap();
        std::fs::write(root.join(".bee").join("config.json"), r#"{"product_root":"product"}"#)
            .unwrap();
        assert_eq!(resolve_product_root(root).unwrap(), root.join("product"));
        // missing dir -> Node warns -> delegate
        std::fs::write(root.join(".bee").join("config.json"), r#"{"product_root":"missing"}"#)
            .unwrap();
        assert!(resolve_product_root(root).is_none());
        // non-string -> Node warns -> delegate
        std::fs::write(root.join(".bee").join("config.json"), r#"{"product_root":42}"#).unwrap();
        assert!(resolve_product_root(root).is_none());
    }

    // ── featureBacklogRank (R6, cells claim-next's cross-lane ordering) ────

    #[test]
    fn feature_backlog_rank_reads_the_feature_column_then_the_pbi_fold() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        // No backlog at all → an empty map (never a delegate).
        assert!(feature_backlog_rank(root).unwrap().is_empty());

        // Legacy table: status-grouped weight, stable within a group, and the
        // BEST-ranked occurrence of a feature wins.
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(
            root.join("docs").join("backlog.md"),
            "# B\n\n| ID | Story | Status | Feature |\n|----|-------|--------|---------|\n\
             | P1 | a | done | gamma |\n\
             | P2 | b | proposed | beta |\n\
             | P3 | c | in-flight | alpha |\n\
             | P4 | d | in-flight | \u{2014} |\n\
             | P5 | e | done | alpha |\n",
        )
        .unwrap();
        let rank = feature_backlog_rank(root).unwrap();
        assert_eq!(rank.get("alpha"), Some(&0));
        assert_eq!(rank.get("beta"), Some(&2));
        assert_eq!(rank.get("gamma"), Some(&3));
        assert_eq!(rank.get("\u{2014}"), None, "the placeholder never claims a slug");

        // A table with no Feature column contributes nothing.
        std::fs::write(
            root.join("docs").join("backlog.md"),
            "| ID | Status |\n|----|--------|\n| P1 | done |\n",
        )
        .unwrap();
        assert!(feature_backlog_rank(root).unwrap().is_empty());

        // Fold-first: one kind:'pbi' event and the table is ignored entirely.
        write_backlog(
            root,
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-0002\",\"status\":\"done\",\"feature\":\"zeta\"}\n\
             {\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-0001\",\"status\":\"in-flight\",\"feature\":\"omega\"}\n\
             {\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"p-0003\",\"status\":\"in-flight\",\"feature\":\"zeta\"}\n",
        );
        let folded = feature_backlog_rank(root).unwrap();
        // weight asc, then id.localeCompare: p-0001(0) p-0003(1) p-0002(2).
        assert_eq!(folded.get("omega"), Some(&0));
        assert_eq!(folded.get("zeta"), Some(&1), "best-ranked occurrence wins");

        // A legacy id outside the old byte-order alphabet ranks too — the
        // guard that used to delegate on it is retired.
        write_backlog(
            root,
            "{\"kind\":\"pbi\",\"event\":\"add\",\"id\":\"P50\",\"status\":\"done\",\"feature\":\"z\"}\n",
        );
        let legacy = feature_backlog_rank(root).unwrap();
        assert_eq!(legacy.get("z"), Some(&0));
    }

    // ── backlog add: honest refusals ───────────────────────────────────────

    /// Build the ParsedArgs `try_native` would hand `run_add`, minus the
    /// lifted-out `--queue-submit`.
    fn add_args(tokens: &[&str]) -> ParsedArgs {
        let owned: Vec<OsString> = tokens.iter().map(OsString::from).collect();
        parse_shape(&owned, &["type", "title", "severity", "layer", "detail", "feature"])
            .expect("well-formed fixture argv")
    }

    #[test]
    fn backlog_add_refusal_names_the_missing_required_flag() {
        // The reproduction that opened this cell: the router answered "its
        // required arguments are all present" for an argv missing --type.
        let msg = add_refusal(&add_args(&["--title", "smoketitle"])).expect("a refusal");
        assert!(msg.starts_with("bee backlog add: missing required flags "), "{msg}");
        assert!(msg.contains("--type"), "{msg}");
        assert!(msg.contains("--severity"), "{msg}");
        assert!(msg.contains("--layer"), "{msg}");
        assert!(msg.contains("Nothing was written."), "{msg}");

        // One miss is named on its own, in the singular.
        let one = add_refusal(&add_args(&["--title", "t", "--severity", "P3", "--layer", "cli"]))
            .expect("a refusal");
        assert!(one.starts_with("bee backlog add: missing required flag --type."), "{one}");

        // An empty value is a miss too (requireFlag rejects ''), and the
        // complete argv is not refused at all.
        assert!(add_refusal(&add_args(&[
            "--type", "friction", "--title", "", "--severity", "P3", "--layer", "cli",
        ]))
        .expect("a refusal")
        .contains("--title"));
        assert_eq!(
            add_refusal(&add_args(&[
                "--type", "friction", "--title", "t", "--severity", "P3", "--layer", "cli",
            ])),
            None
        );
    }

    #[test]
    fn backlog_add_refusal_names_the_out_of_enum_value() {
        let sev = add_refusal(&add_args(&[
            "--type", "friction", "--title", "t", "--severity", "P9", "--layer", "cli",
        ]))
        .expect("a refusal");
        assert!(sev.contains("--severity \"P9\" is not one of P1|P2|P3"), "{sev}");
        assert!(sev.contains("Nothing was written."), "{sev}");

        let ty = add_refusal(&add_args(&[
            "--type", "bogus", "--title", "t", "--severity", "P3", "--layer", "cli",
        ]))
        .expect("a refusal");
        assert!(ty.contains("--type \"bogus\" is not a backlog row type"), "{ty}");
        assert!(ty.contains("bee backlog add --help"), "{ty}");
    }

    #[test]
    fn backlog_add_refusal_names_the_over_length_field() {
        let long_title = "t".repeat(BACKLOG_MAX_TITLE + 1);
        let title = add_refusal(&add_args(&[
            "--type", "friction", "--title", &long_title, "--severity", "P3", "--layer", "cli",
        ]))
        .expect("a refusal");
        assert!(
            title.contains(&format!("--title is {} characters", BACKLOG_MAX_TITLE + 1)),
            "{title}"
        );
        assert!(
            title.contains(&format!("over the {BACKLOG_MAX_TITLE}-character limit")),
            "{title}"
        );

        // The limit itself is not over it, and --layer is named as --layer.
        let at_limit = "t".repeat(BACKLOG_MAX_TITLE);
        assert_eq!(
            add_refusal(&add_args(&[
                "--type", "friction", "--title", &at_limit, "--severity", "P3", "--layer", "cli",
            ])),
            None
        );
        let long_layer = "l".repeat(BACKLOG_MAX_LAYER + 1);
        let layer = add_refusal(&add_args(&[
            "--type", "friction", "--title", "t", "--severity", "P3", "--layer", &long_layer,
        ]))
        .expect("a refusal");
        assert!(layer.contains("--layer is"), "{layer}");
        assert!(!layer.contains("--title is"), "{layer}");
    }

    const BACKLOG_ADD_CHILD: &str = "verbs::backlog::tests::backlog_add_child";

    /// Runs ONLY as a child of the test below — drives the REAL
    /// `bee backlog add` door with the argv in `BEE_TEST_ADD_ARGV`, resolving
    /// its store root off its own (process-global) cwd.
    #[test]
    #[ignore = "spawned by backlog_add_refuses_without_touching_the_store"]
    fn backlog_add_child() {
        let raw = std::env::var("BEE_TEST_ADD_ARGV").expect("BEE_TEST_ADD_ARGV");
        let args: Vec<OsString> = raw.split('\u{1f}').map(OsString::from).collect();
        try_native(&args, Instant::now()).expect("`backlog add` must be served natively");
    }

    fn backlog_add_run(root: &Path, args: &[&str]) -> String {
        let exe = std::env::current_exe().expect("test binary path");
        let out = std::process::Command::new(&exe)
            .args([
                "--exact",
                BACKLOG_ADD_CHILD,
                "--ignored",
                "--test-threads",
                "1",
                "--nocapture",
            ])
            .current_dir(root)
            .env("BEE_TEST_ADD_ARGV", args.join("\u{1f}"))
            .output()
            .expect("spawn the test binary");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }

    /// The end-to-end half of the three tests above: the refusal the caller
    /// actually sees names the real problem, is never the router's generic
    /// argument-shape line, and leaves `.bee/backlog.jsonl` byte-identical —
    /// while the same door still appends exactly one row for a valid call.
    #[test]
    fn backlog_add_refuses_without_touching_the_store() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#)
            .unwrap();
        let store = backlog_jsonl_path(root);
        let seed = "{\"ts\":\"2020-01-01T00:00:00.000Z\",\"type\":\"debt\",\"title\":\"seed\"}\n";
        std::fs::write(&store, seed).unwrap();

        let long_title = "t".repeat(BACKLOG_MAX_TITLE + 1);
        let cases: Vec<(&str, Vec<&str>, Vec<String>)> = vec![
            (
                "missing --type",
                vec!["backlog", "add", "--json", "--title", "smoketitle"],
                vec!["missing required flags".into(), "--type".into()],
            ),
            (
                "out-of-enum --severity",
                vec![
                    "backlog", "add", "--json", "--type", "friction", "--title", "smoketitle",
                    "--severity", "P9", "--layer", "cli",
                ],
                vec!["--severity".into(), "is not one of P1|P2|P3".into()],
            ),
            (
                "over-length --title",
                vec![
                    "backlog", "add", "--json", "--type", "friction", "--title", &long_title,
                    "--severity", "P3", "--layer", "cli",
                ],
                vec![
                    format!("--title is {} characters", BACKLOG_MAX_TITLE + 1),
                    format!("over the {BACKLOG_MAX_TITLE}-character limit"),
                ],
            ),
        ];
        for (what, argv, wants) in cases {
            let out = backlog_add_run(root, &argv);
            for want in &wants {
                assert!(out.contains(want.as_str()), "{what}: {out}");
            }
            assert!(
                !out.contains("unsupported argument shape"),
                "{what}: still the router's generic diagnosis: {out}"
            );
            assert_eq!(
                std::fs::read(&store).unwrap(),
                seed.as_bytes(),
                "{what}: the store must be byte-identical after a refusal"
            );
        }

        // The success path is unchanged: exactly one row, appended.
        let out = backlog_add_run(
            root,
            &[
                "backlog", "add", "--json", "--type", "friction", "--title", "smoketitle",
                "--severity", "P3", "--layer", "probe",
            ],
        );
        assert!(!out.contains("\"error\""), "{out}");
        let rows = std::fs::read_to_string(&store).unwrap();
        let lines: Vec<&str> = rows.lines().collect();
        assert_eq!(lines.len(), 2, "{rows}");
        assert!(lines[0].contains("\"title\":\"seed\""), "{rows}");
        let row: Value = serde_json::from_str(lines[1]).expect("the appended row is JSON");
        assert_eq!(row["type"], "friction");
        assert_eq!(row["title"], "smoketitle");
        assert_eq!(row["severity"], "P3");
        assert_eq!(row["layer"], "probe");
    }

    #[test]
    fn fix_at_identity_backlog_add_still_appends_the_same_title_under_a_new_feature() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#)
            .unwrap();
        write_backlog(
            root,
            "{\"ts\":\"2026-01-01T00:00:00.000Z\",\"type\":\"finding\",\"title\":\"wrote before reserving\",\"detail\":\"d\",\"severity\":\"P3\",\"layer\":\"fix-at:check\",\"feature\":\"alpha\"}\n",
        );

        let out = backlog_add_run(
            root,
            &[
                "backlog", "add", "--json", "--type", "finding", "--title", "wrote before reserving",
                "--severity", "P3", "--layer", "fix-at:check", "--feature", "beta",
            ],
        );
        assert!(!out.contains("\"error\""), "{out}");
        let rows = read_jsonl(&backlog_jsonl_path(root)).rows;
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[1]["feature"], "beta");
        assert_eq!(rows[1]["title"], "wrote before reserving");
        assert_eq!(rows[1]["layer"], "fix-at:check");
    }

    const BRIEF_CHILD: &str = "verbs::backlog::tests::backlog_brief_child";

    #[test]
    #[ignore = "spawned by the owner-brief door tests"]
    fn backlog_brief_child() {
        let raw = std::env::var("BEE_TEST_BRIEF_ARGV").expect("BEE_TEST_BRIEF_ARGV");
        let args: Vec<OsString> = raw.split('\u{1f}').map(OsString::from).collect();
        let code = try_native(&args, Instant::now()).expect("served natively");
        println!("child-exit-failure: {}", format!("{code:?}") == format!("{:?}", ExitCode::FAILURE));
    }

    fn brief_run(root: &Path, args: &[&str]) -> (bool, String) {
        let exe = std::env::current_exe().expect("test binary path");
        let out = std::process::Command::new(&exe)
            .args(["--exact", BRIEF_CHILD, "--ignored", "--test-threads", "1", "--nocapture"])
            .current_dir(root)
            .env("BEE_TEST_BRIEF_ARGV", args.join("\u{1f}"))
            .output()
            .expect("spawn the test binary");
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(text.contains("child-exit-failure: "), "{text}");
        (!text.contains("child-exit-failure: true"), text)
    }

    fn brief_repo() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(tmp.path()).unwrap().join("repo");
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee/onboarding.json"), r#"{"version":1,"completed":true}"#).unwrap();
        let drafts = dunce::canonicalize(tmp.path()).unwrap().join("drafts");
        std::fs::create_dir_all(&drafts).unwrap();
        (tmp, root, drafts)
    }

    fn valid_brief() -> String {
        format!(
            "---\ntitle: Một việc rõ ràng\naudience: owner\nsize: S\nask: build\n---\n**Là gì:** {}\n**Vì sao:** Một.\n**Nguồn gốc:** Hai.\n**Chi phí và rủi ro:** Ba.\n**Anh cần làm:** Bốn.\n**Chuẩn xong:**\n- Năm.\n- Sáu.\n",
            "chữ ".repeat(130)
        )
    }

    fn json_out(text: &str) -> Value {
        let start = text.find('{').expect("a JSON object");
        let end = text.rfind('}').expect("a JSON object");
        serde_json::from_str(&text[start..=end]).expect("JSON")
    }

    #[test]
    fn pbi_add_with_a_valid_brief_stores_it_byte_identical() {
        let (_tmp, root, drafts) = brief_repo();
        let draft = drafts.join("b.md");
        std::fs::write(&draft, valid_brief().replace('\n', "\r\n")).unwrap();
        let (ok, out) = brief_run(
            &root,
            &["backlog", "pbi", "add", "--title", "t", "--id", "p-0000abcd", "--brief-file", draft.to_str().unwrap(), "--json"],
        );
        assert!(ok, "{out}");
        let v = json_out(&out);
        assert_eq!(v["brief"], "ok", "{out}");
        assert_eq!(v["brief_path"], "docs/briefs/p-0000abcd.md");
        assert_eq!(
            std::fs::read(root.join("docs/briefs/p-0000abcd.md")).unwrap(),
            std::fs::read(&draft).unwrap()
        );
    }

    #[test]
    fn a_vague_cos_warns_on_add_and_propose_and_the_row_is_still_added() {
        let (_tmp, root, _drafts) = brief_repo();
        for argv in [
            vec!["backlog", "pbi", "add", "--title", "t", "--cos", "make the parser better", "--json"],
            vec!["backlog", "propose", "--story", "s", "--cos", "make it nicer", "--json"],
        ] {
            let (ok, out) = brief_run(&root, &argv);
            assert!(ok, "{out}");
            assert!(out.contains("cos is not checkable"), "{out}");
        }
        let rows = std::fs::read_to_string(backlog_jsonl_path(&root)).unwrap();
        assert_eq!(rows.lines().count(), 2, "{rows}");
    }

    #[test]
    fn a_cos_naming_a_command_or_a_path_prints_no_warning() {
        let (_tmp, root, _drafts) = brief_repo();
        for cos in [
            "`cargo test` passes",
            "packages/bee-rs/src/main.rs has no unwrap",
            "see src/lib.rs:42 is gone",
        ] {
            let (ok, out) = brief_run(&root, &["backlog", "pbi", "add", "--title", "t", "--cos", cos, "--json"]);
            assert!(ok, "{out}");
            assert!(!out.contains("cos is not checkable"), "{cos}: {out}");
        }
    }

    #[test]
    fn a_malformed_brief_refuses_the_add_and_writes_nothing() {
        let (_tmp, root, drafts) = brief_repo();
        let draft = drafts.join("bad.md");
        std::fs::write(&draft, valid_brief().replace("ask: build", "ask: maybe").replace("Một.", "brief.rs")).unwrap();
        for argv in [
            vec!["backlog", "pbi", "add", "--title", "t"],
            vec!["backlog", "propose", "--story", "s", "--cos", "c"],
        ] {
            let mut argv = argv.clone();
            argv.extend(["--brief-file", draft.to_str().unwrap()]);
            let (ok, out) = brief_run(&root, &argv);
            assert!(!ok, "{out}");
            assert!(out.contains("is malformed — nothing was added"), "{out}");
            assert!(out.contains("ask is \"maybe\""), "{out}");
            assert!(out.contains("names a file: brief.rs"), "{out}");
            assert!(!backlog_jsonl_path(&root).exists(), "{out}");
            assert!(!root.join("docs/briefs").exists(), "{out}");
        }
    }

    #[test]
    fn an_add_without_a_brief_is_kept_and_flagged() {
        let (_tmp, root, drafts) = brief_repo();
        let (ok, out) = brief_run(&root, &["backlog", "pbi", "add", "--title", "t", "--id", "p-0000beef"]);
        assert!(ok, "{out}");
        assert!(
            out.contains("warning: no owner brief — write docs/briefs/p-0000beef.md and check it with: bee backlog briefs --id p-0000beef"),
            "{out}"
        );
        let (_, out) = brief_run(&root, &["backlog", "pbi", "add", "--title", "u", "--id", "p-0000feed", "--json"]);
        assert_eq!(json_out(&out)["brief"], "missing", "{out}");
        assert_eq!(fold_pbis(&root).order.len(), 2);

        let (ok, out) = brief_run(&root, &["backlog", "propose", "--story", "s", "--cos", "c", "--json"]);
        assert!(ok, "{out}");
        assert_eq!(json_out(&out)["brief"], "missing", "{out}");
        let draft = drafts.join("p.md");
        std::fs::write(&draft, valid_brief()).unwrap();
        let (ok, out) = brief_run(
            &root,
            &["backlog", "propose", "--story", "s", "--cos", "c", "--brief-file", draft.to_str().unwrap(), "--json"],
        );
        assert!(ok, "{out}");
        let v = json_out(&out);
        assert_eq!(v["brief"], "ok", "{out}");
        let stored = root.join(v["brief_path"].as_str().unwrap());
        assert_eq!(std::fs::read(stored).unwrap(), valid_brief().into_bytes());
    }

    #[test]
    fn briefs_exits_one_while_any_brief_is_missing_or_malformed() {
        let (_tmp, root, _drafts) = brief_repo();
        let (ok, out) = brief_run(&root, &["backlog", "briefs"]);
        assert!(ok, "{out}");
        assert!(out.contains("0 item(s), 0 without a valid owner brief"), "{out}");

        brief_run(&root, &["backlog", "pbi", "add", "--title", "t", "--id", "p-00000abc"]);
        let (ok, out) = brief_run(&root, &["backlog", "briefs", "--id", "p-00000abc"]);
        assert!(!ok, "{out}");
        assert!(out.contains("MISSING docs/briefs/p-00000abc.md"), "{out}");
        let (ok, out) = brief_run(&root, &["backlog", "briefs"]);
        assert!(!ok, "{out}");
        assert!(out.contains("MISSING pbi p-00000abc — t"), "{out}");
        assert!(out.contains("1 item(s), 1 without a valid owner brief"), "{out}");

        std::fs::create_dir_all(root.join("docs/briefs")).unwrap();
        std::fs::write(root.join("docs/briefs/p-00000abc.md"), "no frontmatter\n").unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "briefs", "--id", "p-00000abc"]);
        assert!(!ok, "{out}");
        assert!(out.contains("MALFORMED docs/briefs/p-00000abc.md"), "{out}");
        assert!(out.contains("    the brief does not start with a --- frontmatter line"), "{out}");

        std::fs::write(root.join("docs/briefs/p-00000abc.md"), valid_brief()).unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "briefs", "--id", "p-00000abc"]);
        assert!(ok, "{out}");
        assert!(out.contains("ok docs/briefs/p-00000abc.md"), "{out}");
        let (ok, out) = brief_run(&root, &["backlog", "briefs", "--json"]);
        assert!(ok, "{out}");
        assert_eq!(json_out(&out)["problems"], 0, "{out}");
    }

    fn finding_line(ts: &str, title: &str) -> String {
        format!("{{\"ts\":\"{ts}\",\"type\":\"finding\",\"title\":\"{title}\",\"detail\":\"d\",\"severity\":\"P3\",\"layer\":\"fix-at:check\",\"feature\":\"f\"}}\n")
    }

    fn backlog_rows(root: &Path) -> Vec<Value> {
        std::fs::read_to_string(root.join(".bee/backlog.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn close_args(cmd: &str) -> Vec<&str> {
        vec![
            "backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "strip prefix", "--guard", "a rule",
            "--guard-cmd", cmd, "--red-proof", "red once", "--commit", "abc123",
        ]
    }

    #[test]
    fn backlog_add_refuses_backlog_closed_on_a_fix_at_layer_and_names_the_verb() {
        let msg = add_refusal(&add_args(&[
            "--type", "backlog-closed", "--title", "t", "--severity", "P3", "--layer", "fix-at:check",
        ]))
        .expect("a refusal");
        assert!(msg.contains("bee backlog fix-at close"), "{msg}");
        assert_eq!(
            add_refusal(&add_args(&["--type", "backlog-closed", "--title", "t", "--severity", "P3", "--layer", "cli"])),
            None
        );
    }

    #[test]
    fn backlog_fix_at_close_refuses_without_proof_or_on_a_red_guard_and_appends_the_proof_keys() {
        let (_tmp, root, _) = brief_repo();
        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();

        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "strip prefix", "--guard", "a rule", "--guard-cmd", "true", "--red-proof", ""]);
        assert!(!ok && out.contains("--red-proof must not be empty"), "{out}");
        let (ok, out) = brief_run(&root, &close_args("echo boom-line; exit 3"));
        assert!(!ok && out.contains("exited with 3") && out.contains("boom-line"), "{out}");
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "nope", "--guard", "g", "--guard-cmd", "true", "--red-proof", "r"]);
        assert!(!ok && out.contains("no fix-at group"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before);

        let (ok, out) = brief_run(&root, &close_args("true"));
        assert!(ok, "{out}");
        let rows = backlog_rows(&root);
        let close = rows.last().unwrap();
        assert_eq!(close["type"], "backlog-closed");
        assert_eq!(close["layer"], "fix-at:check");
        assert_eq!(close["guard_cmd"], "true");
        assert_eq!(close["red_proof"], "red once");
        assert_eq!(close["commit"], "abc123");
        let (ok, out) = brief_run(&root, &close_args("true"));
        assert!(!ok && out.contains("already Closed"), "{out}");
    }

    #[test]
    fn backlog_fix_at_close_upgrades_a_guardless_close_to_a_proven_one() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "strip prefix", "fix-at:check", ""));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let (ok, out) = brief_run(&root, &close_args("true"));
        assert!(ok, "{out}");
        let rows = backlog_rows(&root);
        assert_eq!(rows.last().unwrap()["guard_cmd"], "true");
        assert_eq!(ledger_of(&root).find("fix-at:check", "strip prefix").unwrap().guard_cmd(), Some("true"));
        let (ok, out) = brief_run(&root, &close_args("true"));
        assert!(!ok && out.contains("already Closed"), "{out}");
    }

    fn recurred_group(root: &Path, recorded: &str) {
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "strip prefix", "fix-at:check", recorded));
        seed.push_str(&finding_line("2026-01-03T00:00:00.000Z", "strip prefix"));
        std::fs::write(root.join(".bee/backlog.jsonl"), seed).unwrap();
    }

    const REPLAY_CLOSE: [&str; 11] = [
        "backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "strip prefix", "--guard", "a rule",
        "--red-proof", "red once",
    ];

    #[test]
    fn backlog_fix_at_close_replays_the_recorded_guard_cmd_and_records_the_exit_code() {
        let (_tmp, root, _) = brief_repo();
        recurred_group(&root, "true");
        let (ok, out) = brief_run(&root, &REPLAY_CLOSE);
        assert!(ok, "{out}");
        let rows = backlog_rows(&root);
        let close = rows.last().unwrap();
        assert_eq!(close["guard_cmd"], "true");
        assert_eq!(close["replay_exit"], 0);
    }

    #[test]
    fn backlog_fix_at_close_refuses_when_the_recorded_replay_is_red_now() {
        let (_tmp, root, _) = brief_repo();
        recurred_group(&root, "echo still-red; exit 4");
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();
        let (ok, out) = brief_run(&root, &REPLAY_CLOSE);
        assert!(!ok && out.contains("exited with 4") && out.contains("still-red"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before);
    }

    #[test]
    fn backlog_fix_at_close_refuses_a_caller_command_that_is_not_the_recorded_replay() {
        let (_tmp, root, _) = brief_repo();
        recurred_group(&root, "exit 4");
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();
        let mut args = REPLAY_CLOSE.to_vec();
        args.extend(["--guard-cmd", "true"]);
        let (ok, out) = brief_run(&root, &args);
        assert!(!ok && out.contains("is not the replay recorded"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before);
    }

    #[test]
    fn backlog_fix_at_close_refuses_when_no_replay_is_recorded_or_supplied() {
        let (_tmp, root, _) = brief_repo();
        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();
        let (ok, out) = brief_run(&root, &REPLAY_CLOSE);
        assert!(!ok && out.contains("--guard-cmd must not be empty"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before);
    }

    #[test]
    fn backlog_fix_at_close_keeps_a_rejudge_group_only_with_a_reason() {
        let (_tmp, root, _) = brief_repo();
        let row = finding_line("2026-01-01T00:00:00.000Z", "soft label").replace("fix-at:check", "fix-at:rejudge");
        std::fs::write(root.join(".bee/backlog.jsonl"), row).unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "close", "--layer", "fix-at:rejudge", "--title", "soft label", "--kept", "doctrine stands"]);
        assert!(ok, "{out}");
        assert_eq!(backlog_rows(&root).last().unwrap()["guard_cmd"], "");
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "verify"]);
        assert!(ok && out.contains("unverifiable: soft label"), "{out}");
    }

    #[test]
    fn backlog_fix_at_verify_reopens_a_red_guard_as_recurred_and_logs_an_audit_row() {
        let (_tmp, root, _) = brief_repo();
        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let (ok, out) = brief_run(&root, &close_args("test -f guard.flag"));
        assert!(!ok, "{out}");
        std::fs::write(root.join("guard.flag"), "").unwrap();
        let (ok, out) = brief_run(&root, &close_args("test -f guard.flag"));
        assert!(ok, "{out}");
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "verify"]);
        assert!(ok && out.contains("clean — 1 guard(s) green"), "{out}");
        std::fs::remove_file(root.join("guard.flag")).unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "verify", "--json"]);
        assert!(!ok, "{out}");
        let rows = backlog_rows(&root);
        let reopened = rows.last().unwrap();
        assert_eq!(reopened["type"], "finding");
        assert_eq!(reopened["title"], "strip prefix");
        assert_eq!(reopened["detail"], "guard went red: test -f guard.flag");
        let ledger = fix_at::Ledger::from_rows(&rows);
        assert_eq!(ledger.groups[0].state, fix_at::GroupState::Recurred);
        let audit = std::fs::read_to_string(root.join(".bee/audit.jsonl")).unwrap();
        let kinds: Vec<Value> = audit.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()["kind"].clone()).collect();
        assert_eq!(kinds, vec![Value::from("fix-at-upkeep"), Value::from("fix-at-upkeep")]);
    }

    #[test]
    fn backlog_fix_at_next_names_the_recurred_group_before_a_bigger_open_one() {
        let (_tmp, root, _) = brief_repo();
        let mut rows = finding_line("2026-01-01T00:00:00.000Z", "big open");
        rows.push_str(&finding_line("2026-01-02T00:00:00.000Z", "big open"));
        rows.push_str(&finding_line("2026-01-03T00:00:00.000Z", "was closed"));
        rows.push_str("{\"ts\":\"2026-01-04T00:00:00.000Z\",\"type\":\"backlog-closed\",\"title\":\"was closed\",\"layer\":\"fix-at:check\"}\n");
        rows.push_str(&finding_line("2026-01-05T00:00:00.000Z", "was closed"));
        std::fs::write(root.join(".bee/backlog.jsonl"), rows).unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "next", "--json"]);
        assert!(ok, "{out}");
        let group = &json_out(&out)["group"];
        assert_eq!(group["title"], "was closed", "{out}");
        assert_eq!(group["state"], "recurred", "{out}");
    }

    #[test]
    fn backlog_fix_at_promote_keeps_at_most_one_guard_pbi_open() {
        let (_tmp, root, _) = brief_repo();
        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "promote"]);
        assert!(ok && out.contains("Guard: strip prefix"), "{out}");
        let (ok, out) = brief_run(&root, &["backlog", "fix-at", "promote"]);
        assert!(!ok && out.contains("still proposed or in flight"), "{out}");
        let guards = backlog_rows(&root).iter().filter(|r| r["kind"] == "pbi" && r["title"] == "Guard: strip prefix").count();
        assert_eq!(guards, 1);
    }

    const ROUTER_CHILD: &str = "verbs::backlog::tests::backlog_router_child";

    #[test]
    #[ignore = "spawned by the fix-at verb tests"]
    fn backlog_router_child() {
        let raw = std::env::var("BEE_TEST_ROUTER_ARGV").expect("BEE_TEST_ROUTER_ARGV");
        let args: Vec<OsString> = raw.split('\u{1f}').map(OsString::from).collect();
        let code = crate::router::try_native(&args, Instant::now()).expect("served natively");
        println!("child-exit: {code:?}");
    }

    fn bee_in(cwd: &Path, args: &[&str]) -> (String, String) {
        let exe = std::env::current_exe().expect("test binary path");
        let out = std::process::Command::new(&exe)
            .args(["--exact", ROUTER_CHILD, "--ignored", "--test-threads", "1", "--nocapture"])
            .current_dir(cwd)
            .env("BEE_TEST_ROUTER_ARGV", args.join("\u{1f}"))
            .env_remove("BEE_HERDING_WORKER")
            .env_remove("BEE_HERDING_JOB_ID")
            .output()
            .expect("spawn the test binary");
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let code = text
            .split("child-exit: ")
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .unwrap_or_else(|| panic!("no child exit in {text}"))
            .to_string();
        (code, text)
    }

    fn exit_of(code: ExitCode) -> String {
        format!("{code:?}")
    }

    fn close_line(ts: &str, title: &str, layer: &str, guard_cmd: &str) -> String {
        format!(
            "{{\"ts\":\"{ts}\",\"type\":\"backlog-closed\",\"title\":\"{title}\",\"layer\":\"{layer}\",\"feature\":\"f\",\"guard\":\"g\",\"guard_cmd\":\"{guard_cmd}\"}}\n"
        )
    }

    fn ledger_of(root: &Path) -> fix_at::Ledger {
        fix_at::Ledger::from_rows(&backlog_rows(root))
    }

    fn guard_pbis(root: &Path) -> usize {
        backlog_rows(root)
            .iter()
            .filter(|r| r["kind"] == "pbi" && r["event"] == "add" && r["title"].as_str().is_some_and(|t| t.starts_with("Guard: ")))
            .count()
    }

    #[test]
    fn fix_at_verbs_close_refuses_every_unproven_or_wrong_group_and_writes_nothing() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&finding_line("2026-01-02T00:00:00.000Z", "done before"));
        seed.push_str(&close_line("2026-01-03T00:00:00.000Z", "done before", "fix-at:check", "true"));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();
        let base = ["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "strip prefix"];
        let with = |extra: &[&'static str]| -> Vec<&'static str> {
            let mut v: Vec<&str> = base.to_vec();
            v.extend_from_slice(extra);
            v
        };
        let cases: Vec<(Vec<&str>, &str)> = vec![
            (with(&["--guard", "", "--guard-cmd", "true", "--red-proof", "r"]), "--guard must not be empty"),
            (with(&["--guard", "g", "--red-proof", "r"]), "--guard-cmd must not be empty"),
            (with(&["--guard", "g", "--guard-cmd", "true", "--red-proof", ""]), "--red-proof must not be empty"),
            (with(&["--guard", "g", "--guard-cmd", "false", "--red-proof", "r"]), "exited with 1"),
            (
                vec!["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "never filed", "--guard", "g", "--guard-cmd", "true", "--red-proof", "r"],
                "no fix-at group",
            ),
            (
                vec!["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "done before", "--guard", "g", "--guard-cmd", "true", "--red-proof", "r"],
                "already Closed",
            ),
            (with(&["--kept", "doctrine stands"]), "--kept only closes a fix-at:rejudge group"),
        ];
        for (args, why) in cases {
            let (code, out) = bee_in(&root, &args);
            assert_eq!(code, exit_of(ExitCode::FAILURE), "{args:?}: {out}");
            assert!(out.contains(why), "{args:?} did not say {why:?}: {out}");
            assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before, "{args:?} wrote a row");
        }
    }

    #[test]
    fn fix_at_verbs_close_runs_the_guard_from_the_repo_root_and_appends_one_proven_close() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&finding_line("2026-01-02T00:00:00.000Z", "came back"));
        seed.push_str(&close_line("2026-01-03T00:00:00.000Z", "came back", "fix-at:check", "true"));
        seed.push_str(&finding_line("2026-01-04T00:00:00.000Z", "came back"));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let sub = root.join("deep").join("er");
        std::fs::create_dir_all(&sub).unwrap();
        let rows_before = backlog_rows(&root).len();

        let (code, out) = bee_in(&sub, &close_args("test -f .bee/backlog.jsonl"));
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let rows = backlog_rows(&root);
        assert_eq!(rows.len(), rows_before + 1, "{out}");
        let close = rows.last().unwrap();
        assert_eq!(close["type"], "backlog-closed");
        assert_eq!(close["layer"], "fix-at:check");
        assert_eq!(close["title"], "strip prefix");
        assert_eq!(close["guard"], "a rule");
        assert_eq!(close["guard_cmd"], "test -f .bee/backlog.jsonl");
        assert_eq!(close["red_proof"], "red once");
        assert_eq!(close["commit"], "abc123");
        assert_eq!(ledger_of(&root).find("fix-at:check", "strip prefix").unwrap().state, fix_at::GroupState::Closed);

        assert_eq!(ledger_of(&root).find("fix-at:check", "came back").unwrap().state, fix_at::GroupState::Recurred);
        let (code, out) = bee_in(
            &root,
            &["backlog", "fix-at", "close", "--layer", "fix-at:check", "--title", "came back", "--guard", "g2", "--guard-cmd", "true", "--red-proof", "r2"],
        );
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert_eq!(ledger_of(&root).find("fix-at:check", "came back").unwrap().state, fix_at::GroupState::Closed);
    }

    #[test]
    fn fix_at_verbs_close_keeps_a_rejudge_group_with_a_reason_and_no_command() {
        let (_tmp, root, _) = brief_repo();
        let row = finding_line("2026-01-01T00:00:00.000Z", "soft label").replace("fix-at:check", "fix-at:rejudge");
        std::fs::write(root.join(".bee/backlog.jsonl"), row).unwrap();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "close", "--layer", "fix-at:rejudge", "--title", "soft label", "--kept", "doctrine stands"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let rows = backlog_rows(&root);
        assert_eq!(rows.len(), 2, "{out}");
        let close = rows.last().unwrap();
        assert_eq!(close["type"], "backlog-closed");
        assert_eq!(close["layer"], "fix-at:rejudge");
        assert_eq!(close["guard_cmd"], "");
        assert!(close["guard"].as_str().unwrap().contains("doctrine stands"), "{close}");
        assert_eq!(ledger_of(&root).find("fix-at:rejudge", "soft label").unwrap().state, fix_at::GroupState::Closed);
    }

    #[test]
    fn fix_at_verbs_backlog_add_refuses_a_hand_close_on_a_fix_at_layer_and_names_fix_at_close() {
        let (_tmp, root, _) = brief_repo();
        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();
        let (code, out) = bee_in(
            &root,
            &["backlog", "add", "--type", "backlog-closed", "--title", "strip prefix", "--severity", "P3", "--layer", "fix-at:check"],
        );
        assert_eq!(code, exit_of(ExitCode::FAILURE), "{out}");
        assert!(out.contains("bee backlog fix-at close"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before);
        assert_eq!(ledger_of(&root).find("fix-at:check", "strip prefix").unwrap().state, fix_at::GroupState::Open);
    }

    #[test]
    fn fix_at_verbs_verify_reopens_a_red_guard_and_lists_a_kept_group_unverifiable() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "broke later");
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "broke later", "fix-at:check", "false"));
        seed.push_str(&finding_line("2026-01-01T00:00:00.000Z", "soft label").replace("fix-at:check", "fix-at:rejudge"));
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "soft label", "fix-at:rejudge", ""));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let rows_before = backlog_rows(&root).len();

        let (code, out) = bee_in(&root, &["backlog", "fix-at", "verify"]);
        assert_eq!(code, exit_of(ExitCode::FAILURE), "{out}");
        assert!(out.contains("unverifiable: soft label"), "{out}");
        let rows = backlog_rows(&root);
        assert_eq!(rows.len(), rows_before + 1, "{out}");
        let filed = rows.last().unwrap();
        assert_eq!(filed["type"], "finding");
        assert_eq!(filed["layer"], "fix-at:check");
        assert_eq!(filed["title"], "broke later");
        let ledger = ledger_of(&root);
        assert_eq!(ledger.find("fix-at:check", "broke later").unwrap().state, fix_at::GroupState::Recurred);
        assert_eq!(ledger.find("fix-at:rejudge", "soft label").unwrap().state, fix_at::GroupState::Closed);
        let audit = std::fs::read_to_string(root.join(".bee/audit.jsonl")).unwrap();
        let upkeep = audit.lines().filter(|l| serde_json::from_str::<Value>(l).unwrap()["kind"] == "fix-at-upkeep").count();
        assert_eq!(upkeep, 1, "{audit}");
    }

    #[test]
    fn fix_at_verbs_next_puts_recurred_first_then_more_findings_then_older() {
        let (_tmp, root, _) = brief_repo();
        let next_title = |seed: &str| -> String {
            std::fs::write(root.join(".bee/backlog.jsonl"), seed).unwrap();
            let (code, out) = bee_in(&root, &["backlog", "fix-at", "next", "--json"]);
            assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
            json_out(&out)["group"]["title"].as_str().unwrap_or("").to_string()
        };
        let mut many = finding_line("2026-01-05T00:00:00.000Z", "many");
        many.push_str(&finding_line("2026-01-06T00:00:00.000Z", "many"));
        many.push_str(&finding_line("2026-01-07T00:00:00.000Z", "many"));
        let older = finding_line("2026-01-01T00:00:00.000Z", "older");
        let newer = finding_line("2026-01-09T00:00:00.000Z", "newer");
        let mut recurred = finding_line("2026-01-02T00:00:00.000Z", "recurred");
        recurred.push_str(&close_line("2026-01-03T00:00:00.000Z", "recurred", "fix-at:check", "true"));
        recurred.push_str(&finding_line("2026-01-10T00:00:00.000Z", "recurred"));

        assert_eq!(next_title(&format!("{many}{older}{newer}{recurred}")), "recurred");
        assert_eq!(next_title(&format!("{newer}{older}{many}")), "many");
        assert_eq!(next_title(&format!("{newer}{older}")), "older");
    }

    #[test]
    fn fix_at_verbs_promote_files_one_guard_pbi_and_holds_while_it_is_open() {
        let (_tmp, root, _) = brief_repo();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "promote"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert_eq!(guard_pbis(&root), 0, "{out}");

        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "promote", "--json"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert_eq!(guard_pbis(&root), 1, "{out}");
        let id = json_out(&out)["id"].as_str().expect("the PBI id").to_string();

        let (code, out) = bee_in(&root, &["backlog", "fix-at", "promote"]);
        assert_eq!(code, exit_of(ExitCode::FAILURE), "{out}");
        assert!(out.contains("still proposed or in flight"), "{out}");
        assert_eq!(guard_pbis(&root), 1, "{out}");

        let (code, out) = bee_in(&root, &["backlog", "pbi", "status", "--id", &id, "--to", "in-flight"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "promote"]);
        assert_eq!(code, exit_of(ExitCode::FAILURE), "{out}");
        assert!(out.contains("still proposed or in flight"), "{out}");
        assert_eq!(guard_pbis(&root), 1, "{out}");
    }

    #[test]
    fn fix_at_verbs_upkeep_fix_at_is_due_for_a_closed_group_until_verify_logs_a_run() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "strip prefix", "fix-at:check", "true"));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let fix_at_item = |out: &str| -> Value {
            json_out(out)["items"].as_array().unwrap().iter().find(|i| i["kind"] == "fix-at").cloned().expect("a fix-at item")
        };

        let (code, out) = bee_in(&root, &["upkeep", "due", "--kind", "fix-at", "--json"]);
        assert_eq!(code, exit_of(ExitCode::from(10)), "{out}");
        assert_eq!(fix_at_item(&out)["due"], true, "{out}");

        let (code, out) = bee_in(&root, &["backlog", "fix-at", "verify"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let (code, out) = bee_in(&root, &["upkeep", "due", "--kind", "fix-at", "--json"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert_eq!(fix_at_item(&out)["due"], false, "{out}");
    }

    #[test]
    fn fix_at_verbs_session_takeup_promotes_one_guard_pbi_only_when_debt_is_open() {
        let (_tmp, root, _) = brief_repo();
        std::fs::create_dir_all(root.join(".bee/sessions")).unwrap();
        std::fs::write(root.join(".bee/sessions/s1.json"), r#"{"id":"s1","work":{"ask":"a","status":"open"}}"#).unwrap();
        let takeup = || {
            let (code, out) = bee_in(&root, &["work", "set", "--session", "s1", "--status", "active"]);
            assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        };

        takeup();
        assert_eq!(guard_pbis(&root), 0);

        std::fs::write(root.join(".bee/backlog.jsonl"), finding_line("2026-01-01T00:00:00.000Z", "strip prefix")).unwrap();
        takeup();
        assert_eq!(guard_pbis(&root), 1);
        takeup();
        assert_eq!(guard_pbis(&root), 1);
    }

    #[test]
    fn fix_at_verbs_upgrade_a_hand_close_with_no_guard_cmd_becomes_a_proven_close_verify_runs() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str("{\"ts\":\"2026-01-02T00:00:00.000Z\",\"type\":\"backlog-closed\",\"title\":\"strip prefix\",\"layer\":\"fix-at:check\",\"feature\":\"f\",\"detail\":\"closed by hand\"}\n");
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "verify"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert!(out.contains("unverifiable: strip prefix"), "{out}");
        let rows_before = backlog_rows(&root).len();

        let (code, out) = bee_in(&root, &close_args("true"));
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let rows = backlog_rows(&root);
        assert_eq!(rows.len(), rows_before + 1, "{out}");
        let close = rows.last().unwrap();
        assert_eq!(close["type"], "backlog-closed");
        assert_eq!(close["title"], "strip prefix");
        assert_eq!(close["guard_cmd"], "true");
        assert_eq!(close["red_proof"], "red once");
        let group = ledger_of(&root);
        let group = group.find("fix-at:check", "strip prefix").unwrap();
        assert_eq!(group.state, fix_at::GroupState::Closed);
        assert_eq!(group.guard_cmd(), Some("true"));

        let rows_before = backlog_rows(&root).len();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "verify"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert!(out.contains("1 guard(s) green, 0 red, 0 unverifiable"), "{out}");
        assert!(!out.contains("unverifiable: "), "{out}");
        assert_eq!(backlog_rows(&root).len(), rows_before, "{out}");
    }

    #[test]
    fn fix_at_verbs_upgrade_refuses_a_group_whose_latest_close_already_has_a_guard_cmd() {
        let (_tmp, root, _) = brief_repo();
        let mut seed = finding_line("2026-01-01T00:00:00.000Z", "strip prefix");
        seed.push_str(&close_line("2026-01-02T00:00:00.000Z", "strip prefix", "fix-at:check", ""));
        seed.push_str(&close_line("2026-01-03T00:00:00.000Z", "strip prefix", "fix-at:check", "true"));
        std::fs::write(root.join(".bee/backlog.jsonl"), &seed).unwrap();
        let before = std::fs::read(root.join(".bee/backlog.jsonl")).unwrap();

        let (code, out) = bee_in(&root, &close_args("true"));
        assert_eq!(code, exit_of(ExitCode::FAILURE), "{out}");
        assert!(out.contains("already Closed"), "{out}");
        assert_eq!(std::fs::read(root.join(".bee/backlog.jsonl")).unwrap(), before, "{out}");
    }

    #[test]
    fn fix_at_verbs_upgrade_a_kept_rejudge_becomes_a_proven_close_verify_runs() {
        let (_tmp, root, _) = brief_repo();
        let row = finding_line("2026-01-01T00:00:00.000Z", "soft label").replace("fix-at:check", "fix-at:rejudge");
        std::fs::write(root.join(".bee/backlog.jsonl"), row).unwrap();
        let (code, out) = bee_in(&root, &["backlog", "fix-at", "close", "--layer", "fix-at:rejudge", "--title", "soft label", "--kept", "doctrine stands"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert_eq!(ledger_of(&root).find("fix-at:rejudge", "soft label").unwrap().guard_cmd(), None);

        let (code, out) = bee_in(
            &root,
            &["backlog", "fix-at", "close", "--layer", "fix-at:rejudge", "--title", "soft label", "--guard", "a lint", "--guard-cmd", "true", "--red-proof", "red once"],
        );
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        let close = backlog_rows(&root).last().unwrap().clone();
        assert_eq!(close["type"], "backlog-closed");
        assert_eq!(close["layer"], "fix-at:rejudge");
        assert_eq!(close["guard_cmd"], "true");
        assert_eq!(close["guard"], "a lint");
        let group = ledger_of(&root);
        let group = group.find("fix-at:rejudge", "soft label").unwrap();
        assert_eq!(group.state, fix_at::GroupState::Closed);
        assert_eq!(group.guard_cmd(), Some("true"));

        let (code, out) = bee_in(&root, &["backlog", "fix-at", "verify"]);
        assert_eq!(code, exit_of(ExitCode::SUCCESS), "{out}");
        assert!(out.contains("1 guard(s) green, 0 red, 0 unverifiable"), "{out}");
        assert!(!out.contains("unverifiable: "), "{out}");
    }
}
