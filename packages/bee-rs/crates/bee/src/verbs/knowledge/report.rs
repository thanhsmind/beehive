// bee knowledge report — read-only recurrence measurement over `bee.critical`
// patterns that carry a `bee.signature`.
//
// Feature: docs/history/knowledge-usable/CONTEXT.md (U8).
//
// Signature (U8, Agent's Discretion): a critical `bee.pattern` concept may
// carry a `bee.signature` string in its frontmatter — a deterministic,
// literally grep-able token an author chooses when the pattern is written
// (e.g. `stale-installed-binary-not-reinstalled-after-merge`). It is a plain
// scalar under the pattern's `bee:` block, unknown to `BEE_KEY_ORDER`, so
// `emit_frontmatter` places it after the known keys — round-trip-canonical
// as long as it is physically the last `bee:` line in the source file
// (`frontmatter.rs`'s `emit_entries`: known keys in `BEE_KEY_ORDER`, then
// unknown keys alphabetically; one unknown key needs no internal sort).
//
// Corpus: every `bee.pattern` concept of the active bundle with
// `bee.critical: true` (`is_critical_pattern` below) — the same pool
// `context.rs`'s critical ranking and `index.rs`'s "Critical patterns"
// section already read. A critical pattern with no signature is NEVER
// guessed at; it renders in `unmeasured` and nowhere else.
//
// Matching (no fuzzy matching, per U8's prohibitions): a signature counts a
// decision-log entry (`.bee/decisions.jsonl`, fields `decision`/`rationale`/
// `alternatives`) or a capture-queue stub (`.bee/capture-queue.jsonl`, kind
// `stub`, fields `outcome`/`area`/`files`) only when the signature string
// appears as a LITERAL substring of that entry's joined text — never
// lowercased, never term-split, never OR-matched the way `knowledge search`
// or `decisions search` score a query. `flush` rows in the capture queue are
// never stubs and are skipped outright.
//
// Date filter: an entry counts only when its own date is strictly AFTER the
// pattern's `timestamp` — compared as calendar days (`date_key`: the first
// 10 bytes of an ISO date/datetime, which is already `YYYY-MM-DD` and sorts
// lexically). A same-day entry does not count as a recurrence; the pattern's
// own authoring day is excluded on purpose so citing the incident that
// PRODUCED the pattern is never counted as its own recurrence.
//
// Read-only (U8's prohibition): no `std::fs::write`/`create_dir_all`/state
// call anywhere in this file. `read_jsonl` (verbs::feedback) is fail-open —
// a missing or corrupt `.bee/*.jsonl` file reads as zero rows, never a
// delegate — so every critical pattern with a signature always gets a
// number, never a gap in the report itself.

#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::state::read_config_raw;
use crate::verbs::feedback::read_jsonl;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{js_trim, keys_known, parse_flags, FlagV, Flags};
use serde_json::{json, Map, Number, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ─── corpus (bee.pattern + bee.critical: true only) ────────────────────────

fn is_critical_pattern(concept: &Concept) -> bool {
    concept.data.get("type").and_then(Value::as_str) == Some("bee.pattern")
        && matches!(bee_of(&concept.data).get("critical"), Some(Value::Bool(true)))
}

pub(crate) fn critical_signatures(root: &Path) -> Vec<(String, String)> {
    let Some(dir) = bundle_dir(root) else { return Vec::new() };
    let Some(mut concepts) = collect_concepts(&dir) else { return Vec::new() };
    concepts.sort_by(|a, b| a.path.cmp(&b.path));
    concepts
        .iter()
        .filter(|c| is_critical_pattern(c))
        .filter_map(|c| {
            let bee = bee_of(&c.data);
            let id = bee.get("id")?.as_str()?.to_string();
            let signature = bee.get("signature")?.as_str()?.to_string();
            Some((id, signature))
        })
        .collect()
}

// ─── matching (literal substring, no fuzzy matching) ───────────────────────

/// The first 10 bytes of an ISO `YYYY-MM-DD` or `YYYY-MM-DDTHH:mm:ss.sssZ`
/// string — the calendar-day key every date comparison below uses. Shorter
/// or malformed input passes through unchanged (an empty/garbage pattern
/// date excludes every entry from ever being "after" it, which is the safe
/// direction: never a guessed recurrence).
fn date_key(raw: &str) -> &str {
    if raw.len() >= 10 {
        &raw[..10]
    } else {
        raw
    }
}

/// A decision-log event's matchable text (D3-style join, literal — no
/// lowercasing).
fn decision_text(entry: &Value) -> String {
    let mut parts = Vec::new();
    for key in ["decision", "rationale", "alternatives"] {
        if let Some(Value::String(s)) = entry.get(key) {
            parts.push(s.clone());
        }
    }
    parts.join("\n")
}

/// A capture-queue stub's matchable text.
fn stub_text(stub: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(Value::String(s)) = stub.get("outcome") {
        parts.push(s.clone());
    }
    if let Some(Value::String(s)) = stub.get("area") {
        parts.push(s.clone());
    }
    if let Some(Value::Array(files)) = stub.get("files") {
        for f in files {
            if let Value::String(s) = f {
                parts.push(s.clone());
            }
        }
    }
    parts.join("\n")
}

/// Recurrence count + last-seen calendar day for one pattern's signature,
/// over BOTH sources. Never delegates: `read_jsonl` already fails open on a
/// missing/corrupt file (empty rows), which is exactly "zero recurrences
/// measured" for a report, not a gap in the report itself.
pub(crate) fn measure_recurrence(root: &Path, signature: &str, pattern_date: &str) -> (usize, Option<String>) {
    let pattern_key = date_key(pattern_date);
    let mut count = 0usize;
    let mut last_seen: Option<String> = None;
    let mut note = |date: &str| {
        let key = date_key(date).to_string();
        if last_seen.as_deref().map(|s| key.as_str() > s).unwrap_or(true) {
            last_seen = Some(key);
        }
    };

    let decisions = read_jsonl(&root.join(".bee").join("decisions.jsonl")).rows;
    for entry in &decisions {
        if !entry.is_object() {
            continue;
        }
        let Some(Value::String(date)) = entry.get("date") else { continue };
        if date_key(date) <= pattern_key {
            continue;
        }
        if !decision_text(entry).contains(signature) {
            continue;
        }
        count += 1;
        note(date);
    }

    let queue = read_jsonl(&root.join(".bee").join("capture-queue.jsonl")).rows;
    for entry in &queue {
        if entry.get("kind").and_then(Value::as_str) != Some("stub") {
            continue;
        }
        let Some(Value::String(date)) = entry.get("at") else { continue };
        if date_key(date) <= pattern_key {
            continue;
        }
        if !stub_text(entry).contains(signature) {
            continue;
        }
        count += 1;
        note(date);
    }

    (count, last_seen)
}

// ─── evidence ladder (el-1): bee.evidence over every bee.pattern concept ──
//
// A second, independent read alongside the signature-recurrence measurement
// above: every `type: bee.pattern` concept in the bundle (critical or not —
// unlike the corpus above, this one is not gated on `bee.critical`), grouped
// by its optional `bee.evidence` rung. Absent counts as `present`, matching
// `check.rs`'s own validity rule (an absent field is never guessed at
// `wired`/`exercised`); a value `check.rs` would warn as `invalid_evidence_state`
// is likewise folded into `present` here — this is a grooming read, not a
// second copy of the validator, and "present" is the safe under-count
// direction for a state bee cannot trust. The `present_only` list is exactly
// the grooming signal U-el-1 asks for: important patterns still stuck at
// doc-only, never wired to an enforcer or exercised by a test.

/// One pattern concept's evidence rung — absent OR an unrecognized value
/// both read as `present` (never guessed higher; `check.rs` owns warning on
/// the unrecognized case).
fn evidence_state(concept: &Concept) -> &'static str {
    match bee_of(&concept.data).get("evidence") {
        Some(Value::String(s)) if s == "wired" => "wired",
        Some(Value::String(s)) if s == "exercised" => "exercised",
        _ => "present",
    }
}

fn is_pattern_concept(concept: &Concept) -> bool {
    concept.data.get("type").and_then(Value::as_str) == Some("bee.pattern")
}

/// Builds the evidence-ladder counts (per state, over every `bee.pattern`
/// concept) and the present-only pattern list, plus the text lines. Pure —
/// concepts in, counts/rows/lines out — no filesystem or store reads.
pub(crate) fn build_evidence_ladder(concepts: &[Concept]) -> (Value, Vec<Value>, Vec<String>) {
    let mut patterns: Vec<&Concept> = concepts.iter().filter(|c| is_pattern_concept(c)).collect();
    patterns.sort_by(|a, b| a.path.cmp(&b.path));

    let mut present = 0usize;
    let mut wired = 0usize;
    let mut exercised = 0usize;
    let mut present_only: Vec<Value> = Vec::new();

    for concept in &patterns {
        match evidence_state(concept) {
            "wired" => wired += 1,
            "exercised" => exercised += 1,
            _ => {
                present += 1;
                let title = str_field(&concept.data, "title").unwrap_or(&concept.path).to_string();
                let mut row = Map::new();
                row.insert("path".into(), Value::String(format!("docs/knowledge/{}", concept.path)));
                row.insert("title".into(), Value::String(title));
                present_only.push(Value::Object(row));
            }
        }
    }

    let mut counts = Map::new();
    counts.insert("present".into(), Value::from(present));
    counts.insert("wired".into(), Value::from(wired));
    counts.insert("exercised".into(), Value::from(exercised));
    let mut ladder = Map::new();
    ladder.insert("counts".into(), Value::Object(counts));
    ladder.insert("present_only".into(), Value::Array(present_only.clone()));

    let mut lines = vec![format!(
        "evidence ladder: {present} present, {wired} wired, {exercised} exercised ({} bee.pattern concept(s); absent/invalid reads as present)",
        patterns.len()
    )];
    for row in &present_only {
        lines.push(format!(
            "PRESENT-ONLY {} — {}",
            row["path"].as_str().unwrap_or_default(),
            row["title"].as_str().unwrap_or_default()
        ));
    }

    (Value::Object(ladder), present_only, lines)
}

// ─── report assembly (pure — root + concepts in, rows + lines out) ────────

/// Builds the measured/unmeasured rows and the text lines over every
/// critical pattern in CONCEPTS, reading recurrence sources from ROOT. Pulled
/// out of `run_report` so it is directly testable without a resolved store
/// root / cwd dance — the same shape `search_bundle` gives `run_search`.
///
/// Returns `(measured, unmeasured, evidence_ladder, lines)` — the fourth
/// element is the JSON object `build_evidence_ladder` above builds; `lines`
/// carries both sections' text, signature-recurrence first.
pub(crate) fn build_report(root: &Path, concepts: &[Concept]) -> (Vec<Value>, Vec<Value>, Value, Vec<String>) {
    let mut criticals: Vec<&Concept> = concepts.iter().filter(|c| is_critical_pattern(c)).collect();
    // Deterministic order (no fuzzy anything here either): path ascending.
    criticals.sort_by(|a, b| a.path.cmp(&b.path));

    let mut measured: Vec<Value> = Vec::new();
    let mut unmeasured: Vec<Value> = Vec::new();
    let mut lines: Vec<String> = Vec::new();

    for concept in &criticals {
        let bee = bee_of(&concept.data);
        let title = str_field(&concept.data, "title").unwrap_or(&concept.path).to_string();
        let path = format!("docs/knowledge/{}", concept.path);

        let signature = match bee.get("signature") {
            Some(Value::String(s)) if !s.is_empty() => s.clone(),
            _ => {
                lines.push(format!("UNMEASURED {path} — {title} (no bee.signature)"));
                let mut row = Map::new();
                row.insert("path".into(), Value::String(path));
                row.insert("title".into(), Value::String(title));
                unmeasured.push(Value::Object(row));
                continue;
            }
        };
        let pattern_date = match concept.data.get("timestamp") {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let (count, last_seen) = measure_recurrence(root, &signature, &pattern_date);
        lines.push(format!(
            "{path} — {title} — signature {signature:?} — {count} recurrence(s){}",
            match &last_seen {
                Some(d) => format!(", last seen {d}"),
                None => String::new(),
            }
        ));
        let mut row = Map::new();
        row.insert("path".into(), Value::String(path));
        row.insert("title".into(), Value::String(title));
        row.insert("signature".into(), Value::String(signature));
        row.insert("count".into(), Value::from(count));
        row.insert("last_seen".into(), last_seen.map(Value::String).unwrap_or(Value::Null));
        measured.push(Value::Object(row));
    }

    lines.push(format!(
        "knowledge report: {} measured critical pattern(s), {} unmeasured (no bee.signature).",
        measured.len(),
        unmeasured.len()
    ));

    let (evidence_ladder, _present_only, ladder_lines) = build_evidence_ladder(concepts);
    lines.extend(ladder_lines);

    (measured, unmeasured, evidence_ladder, lines)
}

const ARMS: [&str; 2] = ["knowledge", "holdout"];
const MIN_PER_ARM: usize = 30;
const SIGNALS: [&str; 4] = ["blocked", "reopened", "red_rounds", "with_mistakes"];

fn closed_cells(root: &Path) -> Vec<Value> {
    let cells_dir = root.join(".bee").join("cells");
    let mut dirs = vec![cells_dir.clone()];
    if let Ok(rd) = std::fs::read_dir(cells_dir.join("archive")) {
        dirs.extend(rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.path()));
    }
    let mut cells = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") || !path.is_file() {
                continue;
            }
            let Some(cell) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
                continue;
            };
            if matches!(cell.get("status").and_then(Value::as_str), Some("capped" | "dropped")) {
                cells.push(cell);
            }
        }
    }
    cells
}

fn recorded_arms(root: &Path, key: &str) -> std::collections::HashMap<String, String> {
    let mut arms = std::collections::HashMap::new();
    for row in read_jsonl(&root.join(".bee").join("logs").join("dispatch.jsonl")).rows {
        if row.get("source").and_then(Value::as_str) != Some("prepare") || row.get("kind").and_then(Value::as_str) != Some("cell") {
            continue;
        }
        let Some(cell) = row.get("cell").and_then(Value::as_str) else { continue };
        let arm = row.get(key).and_then(Value::as_str).unwrap_or_default();
        arms.entry(cell.to_string()).or_insert_with(|| arm.to_string());
    }
    arms
}

fn cell_signals(trace: &Value) -> [bool; 4] {
    let present = |key: &str| !matches!(trace.get(key), None | Some(Value::Null));
    let non_empty = |key: &str| match trace.get(key) {
        Some(Value::Array(a)) => !a.is_empty(),
        _ => false,
    };
    [
        matches!(trace.get("blocked_reason"), Some(Value::String(s)) if !s.is_empty()),
        present("reopened_for_rework") || present("reopened_at"),
        non_empty("attempts"),
        non_empty("mistakes"),
    ]
}

fn rate(count: usize, cells: usize) -> Value {
    if cells == 0 {
        return json!(0.0);
    }
    json!((count as f64 / cells as f64 * 1000.0).round() / 1000.0)
}

const PRINCIPLE_ARMS: [&str; 2] = ["full", "summary"];
const EARLIER_PRINCIPLE_ARMS: [&str; 2] = ["principles", "holdout"];
const PRINCIPLE_ID_PREFIX: &str = "bee-principle-";

pub(crate) fn build_arm_outcomes(root: &Path, key: &str, arm_names: [&str; 2], label: &str) -> (Value, Vec<String>) {
    arm_outcomes(closed_cells(root), &recorded_arms(root, key), arm_names, label)
}

fn arm_outcomes(
    closed: Vec<Value>,
    recorded: &std::collections::HashMap<String, String>,
    arm_names: [&str; 2],
    label: &str,
) -> (Value, Vec<String>) {
    let mut cells = [0usize; 2];
    let mut counts = [[0usize; 4]; 2];
    let mut unrecorded = 0usize;
    for cell in closed {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or_default();
        let Some(arm) = arm_names.iter().position(|a| recorded.get(id).map(String::as_str) == Some(*a)) else {
            unrecorded += 1;
            continue;
        };
        cells[arm] += 1;
        let signals = cell_signals(cell.get("trace").unwrap_or(&Value::Null));
        for (slot, hit) in signals.iter().enumerate() {
            counts[arm][slot] += usize::from(*hit);
        }
    }

    let mut arms = Map::new();
    let mut lines = Vec::new();
    for (arm, name) in arm_names.iter().enumerate() {
        let mut row = Map::new();
        let mut rates = Map::new();
        row.insert("cells".into(), Value::from(cells[arm]));
        for (slot, signal) in SIGNALS.iter().enumerate() {
            row.insert((*signal).into(), Value::from(counts[arm][slot]));
            rates.insert((*signal).into(), rate(counts[arm][slot], cells[arm]));
        }
        row.insert("rates".into(), Value::Object(rates));
        arms.insert((*name).into(), Value::Object(row));
        lines.push(format!(
            "{label} {name}: {} cell(s), {} blocked, {} reopened, {} red round(s), {} with mistakes",
            cells[arm], counts[arm][0], counts[arm][1], counts[arm][2], counts[arm][3]
        ));
    }
    lines.push(format!("{label} unrecorded: {unrecorded} closed cell(s) with no recorded arm"));

    let comparable = cells.iter().all(|c| *c >= MIN_PER_ARM);
    if !comparable {
        lines.push(format!(
            "{label} not comparable: each arm needs {MIN_PER_ARM} cells — {} more {}, {} more {}",
            MIN_PER_ARM.saturating_sub(cells[0]),
            arm_names[0],
            MIN_PER_ARM.saturating_sub(cells[1]),
            arm_names[1]
        ));
    }

    let mut outcomes = Map::new();
    outcomes.insert("arms".into(), Value::Object(arms));
    outcomes.insert("unrecorded".into(), Value::from(unrecorded));
    outcomes.insert("min_per_arm".into(), Value::from(MIN_PER_ARM));
    outcomes.insert("comparable".into(), Value::Bool(comparable));
    (Value::Object(outcomes), lines)
}

fn first_arms_among(rows: &[Value], key: &str, arm_names: [&str; 2]) -> std::collections::HashMap<String, String> {
    let mut arms = std::collections::HashMap::new();
    for row in rows {
        if row.get("source").and_then(Value::as_str) != Some("prepare") || row.get("kind").and_then(Value::as_str) != Some("cell") {
            continue;
        }
        let Some(cell) = row.get("cell").and_then(Value::as_str) else { continue };
        let Some(arm) = row.get(key).and_then(Value::as_str).filter(|a| arm_names.contains(a)) else { continue };
        arms.entry(cell.to_string()).or_insert_with(|| arm.to_string());
    }
    arms
}

pub(crate) fn build_principle_outcomes(root: &Path) -> (Value, Vec<String>) {
    let rows = read_jsonl(&root.join(".bee").join("logs").join("dispatch.jsonl")).rows;
    let current = first_arms_among(&rows, "principles_arm", PRINCIPLE_ARMS);
    let old = first_arms_among(&rows, "principles_arm", EARLIER_PRINCIPLE_ARMS);
    let mut earlier = [0usize; 2];
    let mut compared = Vec::new();
    for cell in closed_cells(root) {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or_default();
        let old_arm = old.get(id).and_then(|arm| EARLIER_PRINCIPLE_ARMS.iter().position(|a| a == arm));
        match old_arm {
            Some(arm) if !current.contains_key(id) => earlier[arm] += 1,
            _ => compared.push(cell),
        }
    }

    let (mut outcomes, mut lines) = arm_outcomes(compared, &current, PRINCIPLE_ARMS, "principle outcomes");
    let [principles, holdout] = EARLIER_PRINCIPLE_ARMS;
    outcomes["earlier"] = json!({principles: earlier[0], holdout: earlier[1]});
    lines.push(format!(
        "principle outcomes earlier arms, not compared: {principles} {} cell(s), {holdout} {} cell(s)",
        earlier[0], earlier[1]
    ));
    (outcomes, lines)
}

#[derive(Default)]
struct Delivery {
    given: std::collections::HashSet<String>,
    listed: std::collections::HashSet<String>,
    loaded: std::collections::HashSet<String>,
    loaded_no_cell: usize,
    used: std::collections::HashSet<String>,
}

const NEVER_USED_PRINCIPLE_LINES: usize = 10;

pub(crate) fn build_principle_delivery(root: &Path) -> (Value, Vec<String>) {
    let mut ids: std::collections::BTreeMap<String, Delivery> = Default::default();

    for row in read_jsonl(&root.join(".bee").join("logs").join("dispatch.jsonl")).rows {
        let cell = row.get("cell").and_then(Value::as_str).filter(|c| !c.is_empty());
        match row.get("source").and_then(Value::as_str) {
            Some("prepare") => {
                let Some(cell) = cell else { continue };
                let names = |key: &str| row.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str);
                for id in names("skills_full") {
                    ids.entry(id.to_string()).or_default().given.insert(cell.to_string());
                }
                for id in names("skills_listed") {
                    ids.entry(id.to_string()).or_default().listed.insert(cell.to_string());
                }
            }
            Some("load") => {
                let Some(id) = row.get("skill").and_then(Value::as_str) else { continue };
                let delivery = ids.entry(id.to_string()).or_default();
                match cell {
                    Some(cell) => {
                        delivery.loaded.insert(cell.to_string());
                    }
                    None => delivery.loaded_no_cell += 1,
                }
            }
            _ => {}
        }
    }

    let mut closed = std::collections::HashSet::new();
    let mut answered = std::collections::HashSet::new();
    for cell in closed_cells(root) {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or_default();
        let used = cell.get("trace").and_then(|t| t.get("principles_used")).and_then(Value::as_array);
        let none = cell.get("trace").and_then(|t| t.get("no_principles_used")).and_then(Value::as_bool);
        closed.insert(id.to_string());
        if used.is_some() || none == Some(true) {
            answered.insert(id.to_string());
        }
        for slug in used.into_iter().flatten().filter_map(|e| e.get("slug").and_then(Value::as_str)) {
            ids.entry(slug.to_string()).or_default().used.insert(id.to_string());
        }
    }

    let mut totals = [0usize; 5];
    let mut rows = Vec::new();
    let mut never_used: Vec<(&String, usize, usize)> = Vec::new();
    let mut silent = std::collections::BTreeSet::new();
    for (id, delivery) in &ids {
        let counts = [
            delivery.given.len(),
            delivery.listed.difference(&delivery.given).count(),
            delivery.loaded.len(),
            delivery.loaded_no_cell,
            delivery.used.len(),
        ];
        for (total, count) in totals.iter_mut().zip(counts) {
            *total += count;
        }
        let [given, listed, loaded, loaded_no_cell, used] = counts;
        rows.push(json!({"id": id, "given": given, "listed": listed, "loaded": loaded, "loaded_no_cell": loaded_no_cell, "used": used}));
        if id.starts_with(PRINCIPLE_ID_PREFIX) {
            silent.extend(delivery.given.iter().filter(|c| closed.contains(*c) && !answered.contains(*c)));
            let heard = delivery.given.intersection(&answered).count();
            if heard > 0 && used == 0 {
                never_used.push((id, given, heard));
            }
        }
    }
    never_used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let [given, listed, loaded, loaded_no_cell, used] = totals;
    let mut lines = vec![format!(
        "principle delivery: {given} given in full, {listed} listed only, {loaded} loaded, {used} used (cell and id pairs), {loaded_no_cell} load(s) with no cell"
    )];
    let silent = silent.len();
    lines.push(format!("principle delivery: {silent} given cell(s) closed silent about principles"));
    for (id, given, heard) in never_used.iter().take(NEVER_USED_PRINCIPLE_LINES) {
        lines.push(format!("given, never used: {id} — given to {given} cell(s), {heard} answered"));
    }

    let section = json!({
        "ids": rows,
        "totals": {"given": given, "listed": listed, "loaded": loaded, "loaded_no_cell": loaded_no_cell, "used": used},
        "never_used": never_used.iter().map(|(id, given, heard)| json!({"id": id, "given": given, "answered": heard})).collect::<Vec<_>>(),
        "silent": silent,
    });
    (section, lines)
}

pub(crate) fn recorded_feature_arms(root: &Path) -> std::collections::BTreeMap<String, String> {
    let mut arms = std::collections::BTreeMap::new();
    for row in read_jsonl(&root.join(".bee").join("logs").join("dispatch.jsonl")).rows {
        let source = row.get("source").and_then(Value::as_str);
        let kind = row.get("kind").and_then(Value::as_str);
        if source != Some("pack") && kind != Some("advisor") {
            continue;
        }
        let Some(feature) = row.get("feature").and_then(Value::as_str).filter(|f| !f.is_empty()) else { continue };
        let Some(arm) = row.get("knowledge_arm").and_then(Value::as_str).filter(|a| ARMS.contains(a)) else { continue };
        arms.entry(feature.to_string()).or_insert_with(|| arm.to_string());
    }
    arms
}

pub(crate) fn build_feature_outcomes(root: &Path) -> (Value, Vec<String>) {
    let recorded = recorded_feature_arms(root);
    let mut features: [std::collections::BTreeSet<String>; 2] = Default::default();
    let mut cells = [0usize; 2];
    let mut counts = [[0usize; 4]; 2];
    let mut unrecorded: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for cell in closed_cells(root) {
        let Some(feature) = cell.get("feature").and_then(Value::as_str).filter(|f| !f.is_empty()) else { continue };
        let Some(arm) = ARMS.iter().position(|a| recorded.get(feature).map(String::as_str) == Some(*a)) else {
            unrecorded.insert(feature.to_string());
            continue;
        };
        features[arm].insert(feature.to_string());
        cells[arm] += 1;
        let signals = cell_signals(cell.get("trace").unwrap_or(&Value::Null));
        for (slot, hit) in signals.iter().enumerate() {
            counts[arm][slot] += usize::from(*hit);
        }
    }
    for (feature, arm) in &recorded {
        if let Some(i) = ARMS.iter().position(|a| *a == arm) {
            features[i].insert(feature.clone());
        }
    }

    let mut arms = Map::new();
    let mut lines = Vec::new();
    for (arm, name) in ARMS.iter().enumerate() {
        let mut row = Map::new();
        row.insert("features".into(), Value::from(features[arm].len()));
        row.insert("cells".into(), Value::from(cells[arm]));
        for (slot, signal) in SIGNALS.iter().enumerate() {
            row.insert((*signal).into(), Value::from(counts[arm][slot]));
        }
        arms.insert((*name).into(), Value::Object(row));
        lines.push(format!(
            "feature outcomes {name}: {} feature(s), {} cell(s), {} blocked, {} reopened, {} red round(s), {} with mistakes",
            features[arm].len(), cells[arm], counts[arm][0], counts[arm][1], counts[arm][2], counts[arm][3]
        ));
    }
    lines.push(format!("feature outcomes unrecorded: {} feature(s) with no recorded pack", unrecorded.len()));

    let mut section = Map::new();
    section.insert("arms".into(), Value::Object(arms));
    section.insert("unrecorded_features".into(), Value::from(unrecorded.len()));
    (Value::Object(section), lines)
}

const NEVER_USED_MIN_LOADS: usize = 5;
const TOP_CONCEPT_LINES: usize = 10;

pub(crate) fn build_knowledge_used(root: &Path) -> (Value, Vec<String>) {
    let mut answered = 0usize;
    let mut used = 0usize;
    let mut none = 0usize;
    let mut silent = 0usize;
    let mut uses: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

    for cell in closed_cells(root) {
        let trace = cell.get("trace").unwrap_or(&Value::Null);
        let entries: Vec<&Value> = match trace.get("knowledge_used") {
            Some(Value::Array(items)) => items.iter().collect(),
            _ => Vec::new(),
        };
        if !entries.is_empty() {
            answered += 1;
            used += 1;
            for entry in entries {
                let item = match entry {
                    Value::String(s) => Some(s.as_str()),
                    Value::Object(o) => o.get("path").and_then(Value::as_str),
                    _ => None,
                };
                let Some(path) = item.map(js_trim).filter(|p| !p.is_empty()) else { continue };
                *uses.entry(path.to_string()).or_insert(0) += 1;
            }
            continue;
        }
        match trace.get("no_knowledge_used") {
            Some(Value::Bool(true)) => {
                answered += 1;
                none += 1;
            }
            _ => silent += 1,
        }
    }

    let mut ranked: Vec<(String, usize)> = uses.iter().map(|(p, u)| (p.clone(), *u)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut loads: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for row in read_jsonl(&root.join(".bee").join("logs").join("dispatch.jsonl")).rows {
        if row.get("source").and_then(Value::as_str) != Some("prepare") || row.get("kind").and_then(Value::as_str) != Some("cell") {
            continue;
        }
        let Some(Value::Array(listed)) = row.get("learned_context") else { continue };
        for item in listed {
            let Some(raw) = item.as_str() else { continue };
            let path = js_trim(raw);
            if !path.starts_with("docs/knowledge/") {
                continue;
            }
            *loads.entry(path.to_string()).or_insert(0) += 1;
        }
    }
    let mut loaded: Vec<(String, usize)> = loads.iter().map(|(p, n)| (p.clone(), *n)).collect();
    loaded.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut never_used: Vec<(String, usize)> = loads
        .into_iter()
        .filter(|(path, count)| *count >= NEVER_USED_MIN_LOADS && !uses.contains_key(path))
        .collect();
    never_used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut lines = vec![format!(
        "knowledge used: {answered} cell(s) answered ({used} used a concept, {none} none), {silent} silent"
    )];
    for (path, count) in ranked.iter().take(TOP_CONCEPT_LINES) {
        lines.push(format!("  {count}  {path}"));
    }
    for (path, count) in &never_used {
        lines.push(format!("loaded, never used: {path} — loaded {count} time(s)"));
    }

    let mut section = Map::new();
    section.insert("answered".into(), Value::from(answered));
    section.insert("used".into(), Value::from(used));
    section.insert("none".into(), Value::from(none));
    section.insert("silent".into(), Value::from(silent));
    section.insert(
        "concepts".into(),
        Value::Array(
            ranked
                .iter()
                .map(|(path, count)| json!({"path": path, "uses": count}))
                .collect(),
        ),
    );
    section.insert(
        "never_used".into(),
        Value::Array(
            never_used
                .iter()
                .map(|(path, count)| json!({"path": path, "loads": count}))
                .collect(),
        ),
    );
    section.insert(
        "loaded".into(),
        Value::Array(
            loaded
                .iter()
                .map(|(path, count)| json!({"path": path, "loads": count}))
                .collect(),
        ),
    );
    (Value::Object(section), lines)
}

const WRONG_NOTE_CHARS: usize = 120;

pub(crate) fn build_knowledge_wrong(root: &Path) -> (Value, Vec<String>) {
    struct Wrong {
        count: usize,
        notes: Vec<(String, String, String)>,
        stamps: Vec<String>,
    }
    let mut concepts: std::collections::HashMap<String, Wrong> = std::collections::HashMap::new();
    let mut cells = 0usize;

    for cell in closed_cells(root) {
        let trace = cell.get("trace").unwrap_or(&Value::Null);
        let Some(Value::Array(entries)) = trace.get("knowledge_wrong") else { continue };
        let id = cell.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let stamp = trace.get("capped_at").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut counted = false;
        for entry in entries {
            let Some(path) = entry.get("path").and_then(Value::as_str).map(js_trim).filter(|p| !p.is_empty()) else { continue };
            let note = entry.get("wrong").and_then(Value::as_str).map(js_trim).unwrap_or_default();
            counted = true;
            let slot = concepts.entry(path.to_string()).or_insert(Wrong { count: 0, notes: Vec::new(), stamps: Vec::new() });
            slot.count += 1;
            slot.stamps.push(stamp.clone());
            if !note.is_empty() {
                slot.notes.push((stamp.clone(), id.clone(), note.to_string()));
            }
        }
        cells += usize::from(counted);
    }

    let mut ranked: Vec<(String, Wrong)> = concepts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.count.cmp(&a.1.count).then_with(|| a.0.cmp(&b.0)));
    for (_, wrong) in ranked.iter_mut() {
        wrong.notes.sort();
        wrong.stamps.sort();
    }

    let mut lines = vec![format!("reported wrong: {} concept(s) in {cells} cell(s)", ranked.len())];
    for (path, wrong) in ranked.iter().take(TOP_CONCEPT_LINES) {
        lines.push(format!("  {}  {path}", wrong.count));
        if let Some((_, _, note)) = wrong.notes.last() {
            let cut: String = note.chars().take(WRONG_NOTE_CHARS).collect();
            lines.push(format!("      {cut}"));
        }
    }

    let mut section = Map::new();
    section.insert("cells".into(), Value::from(cells));
    section.insert(
        "concepts".into(),
        Value::Array(
            ranked
                .iter()
                .map(|(path, wrong)| {
                    let notes: Vec<&String> = wrong.notes.iter().map(|(_, _, n)| n).collect();
                    json!({"path": path, "wrong_count": wrong.count, "notes": notes, "reported_at": wrong.stamps})
                })
                .collect(),
        ),
    );
    (Value::Object(section), lines)
}

const PULL_CMDS: [&str; 4] = ["knowledge search", "knowledge context", "knowledge show", "knowledge pack"];
const CALLS: usize = PULL_CMDS.len();
const UNBOUND: &str = "(unbound)";

fn pull_row(feature: Option<&str>, counts: &[usize; 5]) -> Value {
    let [search, context, show, pack, calls] = *counts;
    let pulls = search + context + show + pack;
    let mut row = Map::new();
    if let Some(f) = feature {
        row.insert("feature".into(), Value::String(f.to_string()));
    }
    row.insert("search".into(), Value::from(search));
    row.insert("context".into(), Value::from(context));
    row.insert("show".into(), Value::from(show));
    row.insert("pack".into(), Value::from(pack));
    row.insert("pulls".into(), Value::from(pulls));
    row.insert("calls".into(), Value::from(calls));
    row.insert("rate".into(), rate(pulls, calls));
    Value::Object(row)
}

fn pull_line(label: &str, row: &Value) -> String {
    format!(
        "  {label:<28} {:>6} {:>7} {:>5} {:>5} {:>6} {:>6} {:>6}",
        row["search"], row["context"], row["show"], row["pack"], row["pulls"], row["calls"], row["rate"]
    )
}

pub(crate) fn build_pull_rate(root: &Path) -> (Value, Vec<String>) {
    let text = std::fs::read_to_string(root.join(".bee").join("logs").join("timings.jsonl")).unwrap_or_default();
    let mut groups: std::collections::BTreeMap<String, [usize; 5]> = std::collections::BTreeMap::new();
    let mut unbound = [0usize; 5];
    let mut total = [0usize; 5];
    let mut malformed = 0usize;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let parsed = serde_json::from_str::<Value>(line).ok();
        let Some(cmd) = parsed.as_ref().and_then(|v| v.get("cmd")).and_then(Value::as_str) else {
            malformed += 1;
            continue;
        };
        let feature = parsed.as_ref().and_then(|v| v.get("feature")).and_then(Value::as_str);
        let slot = match feature {
            Some(f) => groups.entry(f.to_string()).or_insert([0; 5]),
            None => &mut unbound,
        };
        for target in [slot, &mut total] {
            if let Some(i) = PULL_CMDS.iter().position(|c| *c == cmd) {
                target[i] += 1;
            }
            target[CALLS] += 1;
        }
    }

    let mut rows: Vec<Value> = groups.iter().map(|(f, c)| pull_row(Some(f), c)).collect();
    if unbound[CALLS] > 0 {
        rows.push(pull_row(Some(UNBOUND), &unbound));
    }
    let total_row = pull_row(None, &total);

    let mut lines = vec![
        "Pull rate".to_string(),
        format!("  {:<28} {:>6} {:>7} {:>5} {:>5} {:>6} {:>6} {:>6}", "feature", "search", "context", "show", "pack", "pulls", "calls", "rate"),
    ];
    for row in &rows {
        lines.push(pull_line(row["feature"].as_str().unwrap_or_default(), row));
    }
    lines.push(pull_line("total", &total_row));
    if malformed > 0 {
        lines.push(format!("  {malformed} malformed timings row(s) skipped"));
    }

    let mut section = Map::new();
    section.insert("rows".into(), Value::Array(rows));
    section.insert("total".into(), total_row);
    section.insert("malformed_count".into(), Value::from(malformed));
    (Value::Object(section), lines)
}

// ─── routing ────────────────────────────────────────────────────────────

fn upkeep_line(codes: Option<&[&str]>) -> String {
    match codes {
        Some(codes) => format!("upkeep: due — {}", codes.join(", ")),
        None => "upkeep: not due".to_string(),
    }
}

pub(crate) fn run_report(flags: Flags, json: bool, pre_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["root"]) {
        return None;
    }
    let target = match flags.get("root") {
        None => None,
        Some(FlagV::S(s)) if !s.is_empty() => Some(PathBuf::from(s)),
        Some(_) => return None,
    };
    let ctx = match g_prelude_at("knowledge report", json, pre_json, t0, target.as_deref())? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let dir = bundle_dir(&ctx.root)?;
    let concepts = collect_concepts(&dir)?;

    let (measured, unmeasured, evidence_ladder, mut lines) = build_report(&ctx.root, &concepts);
    let (outcomes, outcome_lines) = build_arm_outcomes(&ctx.root, "knowledge_arm", ARMS, "outcomes");
    lines.extend(outcome_lines);
    let (principles_outcomes, principle_lines) = build_principle_outcomes(&ctx.root);
    lines.extend(principle_lines);
    let (principle_delivery, delivery_lines) = build_principle_delivery(&ctx.root);
    lines.extend(delivery_lines);
    let (feature_outcomes, feature_lines) = build_feature_outcomes(&ctx.root);
    lines.extend(feature_lines);
    let (knowledge_used, knowledge_used_lines) = build_knowledge_used(&ctx.root);
    lines.extend(knowledge_used_lines);
    let (knowledge_wrong, knowledge_wrong_lines) = build_knowledge_wrong(&ctx.root);
    lines.extend(knowledge_wrong_lines);
    let (pull_rate, pull_lines) = build_pull_rate(&ctx.root);
    lines.extend(pull_lines);
    let upkeep_codes = crate::verbs::upkeep_group::knowledge_due_codes(&ctx.root);
    lines.push(upkeep_line(upkeep_codes.as_deref()));

    let mut result = Map::new();
    let measured_count = measured.len();
    let unmeasured_count = unmeasured.len();
    result.insert("measured".into(), Value::Array(measured));
    result.insert("unmeasured".into(), Value::Array(unmeasured));
    result.insert("measured_count".into(), Value::from(measured_count));
    result.insert("unmeasured_count".into(), Value::from(unmeasured_count));
    result.insert("evidence_ladder".into(), evidence_ladder);
    result.insert("outcomes".into(), outcomes);
    result.insert("principles_outcomes".into(), principles_outcomes);
    result.insert("principle_delivery".into(), principle_delivery);
    result.insert("feature_outcomes".into(), feature_outcomes);
    result.insert("knowledge_used".into(), knowledge_used);
    result.insert("knowledge_wrong".into(), knowledge_wrong);
    result.insert("pull_rate".into(), pull_rate);
    result.insert("upkeep_due".into(), Value::Bool(upkeep_codes.is_some()));
    Some(ctx.emit(&Value::Object(result), &lines.join("\n"), 0))
}

// ─── tests ──────────────────────────────────────────────────────────────
