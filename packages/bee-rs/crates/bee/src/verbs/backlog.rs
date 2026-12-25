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
