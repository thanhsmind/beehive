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

    for cell in closed_cells(root) {
        let id = cell.get("id").and_then(Value::as_str).unwrap_or_default();
        let used = cell.get("trace").and_then(|t| t.get("principles_used")).and_then(Value::as_array);
        for slug in used.into_iter().flatten().filter_map(|e| e.get("slug").and_then(Value::as_str)) {
            ids.entry(slug.to_string()).or_default().used.insert(id.to_string());
        }
    }

    let mut totals = [0usize; 5];
    let mut rows = Vec::new();
    let mut never_used: Vec<(&String, usize)> = Vec::new();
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
        if given > 0 && used == 0 && id.starts_with(PRINCIPLE_ID_PREFIX) {
            never_used.push((id, given));
        }
    }
    never_used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));

    let [given, listed, loaded, loaded_no_cell, used] = totals;
    let mut lines = vec![format!(
        "principle delivery: {given} given in full, {listed} listed only, {loaded} loaded, {used} used (cell and id pairs), {loaded_no_cell} load(s) with no cell"
    )];
    for (id, given) in never_used.iter().take(NEVER_USED_PRINCIPLE_LINES) {
        lines.push(format!("given, never used: {id} — given to {given} cell(s)"));
    }

    let section = json!({
        "ids": rows,
        "totals": {"given": given, "listed": listed, "loaded": loaded, "loaded_no_cell": loaded_no_cell, "used": used},
        "never_used": never_used.iter().map(|(id, given)| json!({"id": id, "given": given})).collect::<Vec<_>>(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("docs").join("knowledge");
        std::fs::create_dir_all(&dir).unwrap();
        (tmp, dir)
    }

    fn write(dir: &Path, rel: &str, text: &str) {
        let abs = join_rel(dir, rel);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(abs, text).unwrap();
    }

    fn write_root(root: &Path, rel: &str, lines: &str) {
        let abs = root.join(".bee").join(rel);
        std::fs::create_dir_all(abs.parent().unwrap()).unwrap();
        std::fs::write(abs, lines).unwrap();
    }

    fn critical_pattern(title: &str, timestamp: &str, signature: Option<&str>) -> String {
        let sig_line = signature.map(|s| format!("\n  signature: {s}")).unwrap_or_default();
        format!(
            "---\ntype: bee.pattern\ntitle: {title}\ndescription: {title}\ntimestamp: {timestamp}\nbee:\n  id: {}\n  lifecycle: active\n  polarity: pitfall\n  critical: true{sig_line}\n---\nbody\n",
            title.to_lowercase().replace(' ', "-"),
        )
    }

    /// A plain (non-critical) `bee.pattern` concept carrying an optional
    /// `bee.evidence` value — the evidence-ladder corpus, which (unlike the
    /// signature-recurrence corpus above) is never gated on `bee.critical`.
    fn pattern_with_evidence(title: &str, evidence: Option<&str>) -> String {
        let ev_line = evidence.map(|e| format!("\n  evidence: {e}")).unwrap_or_default();
        format!(
            "---\ntype: bee.pattern\ntitle: {title}\ndescription: {title}\ntimestamp: 2026-08-05\nbee:\n  id: {}\n  lifecycle: active\n  polarity: practice\n  critical: false{ev_line}\n---\nbody\n",
            title.to_lowercase().replace(' ', "-"),
        )
    }

    fn area_concept(id: &str, title: &str) -> String {
        format!(
            "---\ntype: bee.area\ntitle: {title}\ndescription: {title}\ntimestamp: 2026-08-05\nbee:\n  id: {id}\n  lifecycle: active\n---\nbody\n"
        )
    }

    fn uncritical_pattern(title: &str, timestamp: &str) -> String {
        format!(
            "---\ntype: bee.pattern\ntitle: {title}\ndescription: {title}\ntimestamp: {timestamp}\nbee:\n  id: {}\n  lifecycle: active\n  polarity: practice\n  critical: false\n---\nbody\n",
            title.to_lowercase().replace(' ', "-"),
        )
    }

    fn decision_line(date: &str, decision: &str) -> String {
        format!(
            "{{\"id\":\"{date}\",\"type\":\"decide\",\"date\":\"{date}\",\"decision\":\"{decision}\",\"rationale\":\"r\",\"alternatives\":null,\"scope\":\"repo\",\"source\":\"user\",\"confidence\":null}}\n"
        )
    }

    fn stub_line(id: &str, at: &str, outcome: &str) -> String {
        format!(
            "{{\"kind\":\"stub\",\"id\":\"{id}\",\"at\":\"{at}\",\"outcome\":\"{outcome}\",\"dids\":[],\"area\":null,\"files\":[],\"lane\":null}}\n"
        )
    }

    #[test]
    fn signature_bearing_critical_counts_and_dates_after_the_pattern() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write(
            &dir,
            "patterns/sig.md",
            &critical_pattern("Signature thing", "2026-08-05", Some("stale-installed-binary")),
        );
        write_root(
            &root,
            "decisions.jsonl",
            &(decision_line("2026-08-06T00:00:00.000Z", "stale-installed-binary recurred again")
                + &decision_line("2026-08-04T00:00:00.000Z", "stale-installed-binary before the pattern")
                + &decision_line("2026-08-07T00:00:00.000Z", "unrelated decision text")),
        );
        write_root(
            &root,
            "capture-queue.jsonl",
            &stub_line("s1", "2026-08-09T00:00:00.000Z", "stale-installed-binary hit again"),
        );

        let concepts = collect_concepts(&dir).unwrap();
        let concept = concepts.iter().find(|c| c.path == "patterns/sig.md").unwrap();
        let bee = bee_of(&concept.data);
        let signature = bee.get("signature").and_then(Value::as_str).unwrap();
        let pattern_date = concept.data.get("timestamp").and_then(Value::as_str).unwrap();
        let (count, last_seen) = measure_recurrence(&root, signature, pattern_date);
        // The 2026-08-04 decision predates the pattern (excluded); the
        // 2026-08-07 decision postdates it but does not contain the
        // signature (excluded); the 2026-08-06 decision and the 2026-08-09
        // stub both postdate it AND contain the signature (counted).
        assert_eq!(count, 2, "only the after-date, signature-matching rows count");
        assert_eq!(last_seen.as_deref(), Some("2026-08-09"));
    }

    #[test]
    fn same_day_entry_is_not_a_recurrence() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write_root(
            &root,
            "decisions.jsonl",
            &decision_line("2026-08-05T23:00:00.000Z", "same-day-signature hit"),
        );
        let (count, last_seen) = measure_recurrence(&root, "same-day-signature", "2026-08-05");
        assert_eq!(count, 0, "the pattern's own authoring day never counts as its own recurrence");
        assert_eq!(last_seen, None);
    }

    #[test]
    fn matching_is_literal_no_fuzzy_term_splitting() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write_root(
            &root,
            "decisions.jsonl",
            &decision_line("2026-08-06T00:00:00.000Z", "the fan and the out were separate words here"),
        );
        // Both terms present separately, but not as the literal joined
        // signature — a fuzzy/OR matcher would count this; a literal
        // substring matcher must not.
        let (count, _) = measure_recurrence(&root, "fan-out", "2026-08-05");
        assert_eq!(count, 0, "no fuzzy matching — the signature must appear as one literal substring");
    }

    #[test]
    fn flush_events_are_never_counted_as_stubs() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write_root(
            &root,
            "capture-queue.jsonl",
            "{\"kind\":\"flush\",\"id\":\"x\",\"at\":\"2026-08-06T00:00:00.000Z\",\"into\":\"sig-marker\"}\n",
        );
        let (count, _) = measure_recurrence(&root, "sig-marker", "2026-08-05");
        assert_eq!(count, 0, "a flush row is never a stub, whatever its `into` text says");
    }

    #[test]
    fn signatureless_critical_is_unmeasured_never_guessed() {
        let (_tmp, dir) = bundle();
        write(&dir, "patterns/no-sig.md", &critical_pattern("No signature yet", "2026-08-05", None));
        let concepts = collect_concepts(&dir).unwrap();
        let concept = concepts.iter().find(|c| c.path == "patterns/no-sig.md").unwrap();
        assert!(is_critical_pattern(concept));
        assert!(bee_of(&concept.data).get("signature").is_none());
    }

    #[test]
    fn uncritical_pattern_is_never_a_candidate() {
        let (_tmp, dir) = bundle();
        write(&dir, "patterns/mundane.md", &uncritical_pattern("Mundane", "2026-08-05"));
        let concepts = collect_concepts(&dir).unwrap();
        let concept = concepts.iter().find(|c| c.path == "patterns/mundane.md").unwrap();
        assert!(!is_critical_pattern(concept), "critical: false must never enter the report's corpus");
    }

    // ═══ evidence ladder (el-1) ═════════════════════════════════════════════

    #[test]
    fn evidence_ladder_counts_every_state_and_absent_reads_as_present() {
        let (_tmp, dir) = bundle();
        write(&dir, "patterns/a.md", &pattern_with_evidence("Doc only", None));
        write(&dir, "patterns/b.md", &pattern_with_evidence("Wired one", Some("wired")));
        write(&dir, "patterns/c.md", &pattern_with_evidence("Exercised one", Some("exercised")));
        write(&dir, "patterns/d.md", &pattern_with_evidence("Explicit present", Some("present")));
        // A non-pattern concept must never enter the ladder's corpus.
        write(&dir, "areas/x/overview.md", &area_concept("x-area", "X overview"));

        let concepts = collect_concepts(&dir).unwrap();
        let (ladder, present_only, lines) = build_evidence_ladder(&concepts);

        assert_eq!(ladder["counts"]["present"], 2, "absent AND explicit \"present\" both land in present: {ladder}");
        assert_eq!(ladder["counts"]["wired"], 1, "{ladder}");
        assert_eq!(ladder["counts"]["exercised"], 1, "{ladder}");

        let paths: Vec<&str> = present_only.iter().map(|r| r["path"].as_str().unwrap()).collect();
        assert_eq!(
            paths,
            vec!["docs/knowledge/patterns/a.md", "docs/knowledge/patterns/d.md"],
            "present-only, path-sorted, non-patterns excluded"
        );
        assert!(lines.iter().any(|l| l.starts_with("evidence ladder: 2 present, 1 wired, 1 exercised (4 bee.pattern concept(s)")));
        assert!(lines.iter().any(|l| l.contains("PRESENT-ONLY docs/knowledge/patterns/a.md — Doc only")));
        assert!(lines.iter().any(|l| l.contains("PRESENT-ONLY docs/knowledge/patterns/d.md — Explicit present")));
    }

    #[test]
    fn evidence_ladder_folds_an_unrecognized_value_into_present_never_a_new_bucket() {
        let (_tmp, dir) = bundle();
        write(&dir, "patterns/bad.md", &pattern_with_evidence("Bad value", Some("not-a-state")));
        let concepts = collect_concepts(&dir).unwrap();
        let (ladder, present_only, _lines) = build_evidence_ladder(&concepts);
        assert_eq!(ladder["counts"]["present"], 1, "an unrecognized value reads as present here — check.rs owns warning on it: {ladder}");
        assert_eq!(ladder["counts"]["wired"], 0);
        assert_eq!(ladder["counts"]["exercised"], 0);
        assert_eq!(present_only.len(), 1);
        assert_eq!(present_only[0]["path"], "docs/knowledge/patterns/bad.md");
    }

    #[test]
    fn evidence_ladder_is_empty_over_an_empty_bundle() {
        let (ladder, present_only, lines) = build_evidence_ladder(&[]);
        assert_eq!(ladder["counts"]["present"], 0);
        assert_eq!(ladder["counts"]["wired"], 0);
        assert_eq!(ladder["counts"]["exercised"], 0);
        assert!(present_only.is_empty());
        assert!(lines[0].starts_with("evidence ladder: 0 present, 0 wired, 0 exercised (0 bee.pattern concept(s)"));
        assert_eq!(lines.len(), 1, "no PRESENT-ONLY lines when nothing is present-only");
    }

    #[test]
    fn build_report_renders_measured_and_unmeasured_rows_and_skips_uncritical() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write(
            &dir,
            "patterns/sig.md",
            &critical_pattern("Signature thing", "2026-08-05", Some("recur-me")),
        );
        write(&dir, "patterns/no-sig.md", &critical_pattern("Bare thing", "2026-08-06", None));
        write(&dir, "patterns/mundane.md", &uncritical_pattern("Mundane", "2026-08-05"));
        write_root(&root, "decisions.jsonl", &decision_line("2026-08-06T00:00:00.000Z", "recur-me landed again"));

        let concepts = collect_concepts(&dir).unwrap();
        let (measured, unmeasured, evidence_ladder, lines) = build_report(&root, &concepts);

        assert_eq!(measured.len(), 1, "only the signature-bearing critical is measured");
        let row = &measured[0];
        assert_eq!(row["path"], "docs/knowledge/patterns/sig.md");
        assert_eq!(row["signature"], "recur-me");
        assert_eq!(row["count"], 1);
        assert_eq!(row["last_seen"], "2026-08-06");

        assert_eq!(unmeasured.len(), 1, "the signatureless critical is unmeasured, never guessed");
        assert_eq!(unmeasured[0]["path"], "docs/knowledge/patterns/no-sig.md");

        assert!(lines.iter().any(|l| l.contains("recur-me") && l.contains("1 recurrence(s)")));
        assert!(lines.iter().any(|l| l.starts_with("UNMEASURED docs/knowledge/patterns/no-sig.md")));
        // Mundane must never enter the signature-recurrence rows/rows-text —
        // it legitimately appears further down in the evidence-ladder
        // section below (a SEPARATE, non-critical-gated corpus).
        assert!(
            measured.iter().all(|r| r["path"] != "docs/knowledge/patterns/mundane.md")
                && unmeasured.iter().all(|r| r["path"] != "docs/knowledge/patterns/mundane.md"),
            "an uncritical pattern must never appear in either signature-recurrence bucket"
        );
        assert!(lines.iter().any(|l| l.contains("1 measured critical pattern(s), 1 unmeasured")));

        // The evidence ladder is a SEPARATE corpus (every bee.pattern, not
        // just criticals) — Mundane belongs here even though it never enters
        // the signature-recurrence buckets above.
        assert_eq!(evidence_ladder["counts"]["present"], 3, "none of the three patterns set bee.evidence");
        assert_eq!(evidence_ladder["counts"]["wired"], 0);
        assert_eq!(evidence_ladder["counts"]["exercised"], 0);
        assert!(lines.iter().any(|l| l.starts_with("evidence ladder: 3 present, 0 wired, 0 exercised")));
    }

    #[test]
    fn report_never_writes_the_bundle_or_the_logs_it_reads() {
        let (_tmp, dir) = bundle();
        let root = dir.parent().unwrap().parent().unwrap().to_path_buf();
        write(
            &dir,
            "patterns/sig.md",
            &critical_pattern("Signature thing", "2026-08-05", Some("recur-me")),
        );
        write_root(&root, "decisions.jsonl", &decision_line("2026-08-06T00:00:00.000Z", "recur-me landed again"));
        let before_bundle = std::fs::read_to_string(join_rel(&dir, "patterns/sig.md")).unwrap();
        let before_decisions = std::fs::read_to_string(root.join(".bee").join("decisions.jsonl")).unwrap();
        let concepts = collect_concepts(&dir).unwrap();
        let concept = concepts.iter().find(|c| c.path == "patterns/sig.md").unwrap();
        let bee = bee_of(&concept.data);
        let signature = bee.get("signature").and_then(Value::as_str).unwrap();
        let pattern_date = concept.data.get("timestamp").and_then(Value::as_str).unwrap();
        let _ = measure_recurrence(&root, signature, pattern_date);
        assert_eq!(
            std::fs::read_to_string(join_rel(&dir, "patterns/sig.md")).unwrap(),
            before_bundle,
            "knowledge report must never touch the pattern it reads (U8 read-only)"
        );
        assert_eq!(
            std::fs::read_to_string(root.join(".bee").join("decisions.jsonl")).unwrap(),
            before_decisions,
            "knowledge report must never touch the decision log it reads (U8 read-only)"
        );
    }

    #[test]
    fn missing_logs_read_as_zero_recurrences_never_a_delegate() {
        let tmp = tempfile::tempdir().unwrap();
        let (count, last_seen) = measure_recurrence(tmp.path(), "anything", "2026-08-05");
        assert_eq!(count, 0);
        assert_eq!(last_seen, None);
    }

    fn closed_cell(root: &Path, id: &str, trace: Value) {
        let dir = root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        let cell = json!({"id": id, "feature": "demo", "status": "capped", "trace": trace});
        std::fs::write(dir.join(format!("{id}.json")), cell.to_string()).unwrap();
    }

    fn prepare_row(cell: &str, learned: &[&str]) -> String {
        let row = json!({
            "ts": "2026-11-10T00:00:00.000Z",
            "source": "prepare",
            "kind": "cell",
            "cell": cell,
            "learned_context": learned,
        });
        format!("{row}\n")
    }

    fn arm_row(cell: &str, knowledge: &str, principles: Option<&str>) -> String {
        let mut row = json!({"source": "prepare", "kind": "cell", "cell": cell, "knowledge_arm": knowledge});
        if let Some(arm) = principles {
            row["principles_arm"] = json!(arm);
        }
        format!("{row}\n")
    }

    fn arm_fixture(root: &Path) {
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let log = arm_row("a", "knowledge", Some("full"))
            + &arm_row("b", "holdout", Some("full"))
            + &arm_row("c", "knowledge", Some("summary"))
            + &arm_row("d", "holdout", None);
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        closed_cell(root, "a", json!({"blocked_reason": "x"}));
        closed_cell(root, "b", json!({"mistakes": ["m"]}));
        closed_cell(root, "c", json!({"attempts": [{}]}));
        closed_cell(root, "d", json!({}));
    }

    #[test]
    fn principle_outcomes_split_closed_cells_by_the_principles_arm() {
        let tmp = tempfile::tempdir().unwrap();
        arm_fixture(tmp.path());
        let (section, lines) = build_principle_outcomes(tmp.path());
        let p = &section["arms"]["full"];
        assert_eq!(p["cells"], 2, "{section}");
        assert_eq!(p["blocked"], 1);
        assert_eq!(p["with_mistakes"], 1);
        assert_eq!(p["rates"]["blocked"], 0.5);
        let h = &section["arms"]["summary"];
        assert_eq!(h["cells"], 1);
        assert_eq!(h["red_rounds"], 1);
        assert_eq!(section["unrecorded"], 1);
        assert_eq!(section["min_per_arm"], MIN_PER_ARM);
        assert_eq!(section["comparable"], false);
        assert!(lines.iter().any(|l| l == "principle outcomes full: 2 cell(s), 1 blocked, 0 reopened, 0 red round(s), 1 with mistakes"), "{lines:?}");
        assert!(lines.iter().any(|l| l == "principle outcomes summary: 1 cell(s), 0 blocked, 0 reopened, 1 red round(s), 0 with mistakes"), "{lines:?}");
        assert!(lines.iter().any(|l| l == "principle outcomes unrecorded: 1 closed cell(s) with no recorded arm"), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("principle outcomes not comparable") && l.ends_with("28 more full, 29 more summary")), "{lines:?}");
    }

    #[test]
    fn knowledge_outcomes_keep_their_arms_and_text_beside_the_principles_block() {
        let tmp = tempfile::tempdir().unwrap();
        arm_fixture(tmp.path());
        let (section, lines) = build_arm_outcomes(tmp.path(), "knowledge_arm", ARMS, "outcomes");
        assert_eq!(section["arms"]["knowledge"]["cells"], 2, "{section}");
        assert_eq!(section["arms"]["holdout"]["cells"], 2);
        assert_eq!(section["unrecorded"], 0);
        assert!(lines.iter().any(|l| l == "outcomes unrecorded: 0 closed cell(s) with no recorded arm"), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("outcomes not comparable") && l.ends_with("28 more knowledge, 28 more holdout")), "{lines:?}");
    }

    fn mixed_arm_store() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let log = arm_row("p1", "knowledge", Some("full"))
            + &arm_row("p2", "holdout", Some("full"))
            + &arm_row("p3", "knowledge", Some("full"))
            + &arm_row("h1", "knowledge", Some("summary"))
            + &arm_row("h2", "holdout", Some("summary"))
            + &arm_row("m1", "holdout", None)
            + &arm_row("m2", "knowledge", None)
            + &arm_row("open", "knowledge", Some("full"));
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        closed_cell(root, "p1", json!({"blocked_reason": "x"}));
        closed_cell(root, "p2", json!({"reopened_at": "2026-11-10T00:00:00Z"}));
        closed_cell(root, "p3", json!({}));
        closed_cell(root, "h1", json!({"attempts": [{}], "mistakes": ["m"]}));
        closed_cell(root, "h2", json!({"blocked_reason": ""}));
        closed_cell(root, "m1", json!({"mistakes": ["m"]}));
        closed_cell(root, "m2", json!({"reopened_for_rework": true}));
        closed_cell(root, "u", json!({"blocked_reason": "y"}));
        let open = json!({"id": "open", "feature": "demo", "status": "claimed", "trace": {"blocked_reason": "z"}});
        std::fs::write(root.join(".bee").join("cells").join("open.json"), open.to_string()).unwrap();
        tmp
    }

    #[test]
    fn principles_outcomes_on_a_mixed_store_count_only_rows_that_carry_principles_arm() {
        let tmp = mixed_arm_store();
        let (section, lines) = build_principle_outcomes(tmp.path());
        let expected = json!({
            "arms": {
                "full": {
                    "cells": 3, "blocked": 1, "reopened": 1, "red_rounds": 0, "with_mistakes": 0,
                    "rates": {"blocked": 0.333, "reopened": 0.333, "red_rounds": 0.0, "with_mistakes": 0.0}
                },
                "summary": {
                    "cells": 2, "blocked": 0, "reopened": 0, "red_rounds": 1, "with_mistakes": 1,
                    "rates": {"blocked": 0.0, "reopened": 0.0, "red_rounds": 0.5, "with_mistakes": 0.5}
                }
            },
            "unrecorded": 3,
            "earlier": {"principles": 0, "holdout": 0},
            "min_per_arm": 30,
            "comparable": false
        });
        assert_eq!(section, expected);
        assert_eq!(
            lines,
            vec![
                "principle outcomes full: 3 cell(s), 1 blocked, 1 reopened, 0 red round(s), 0 with mistakes".to_string(),
                "principle outcomes summary: 2 cell(s), 0 blocked, 0 reopened, 1 red round(s), 1 with mistakes".to_string(),
                "principle outcomes unrecorded: 3 closed cell(s) with no recorded arm".to_string(),
                "principle outcomes not comparable: each arm needs 30 cells — 27 more full, 28 more summary".to_string(),
                "principle outcomes earlier arms, not compared: principles 0 cell(s), holdout 0 cell(s)".to_string(),
            ]
        );
    }

    #[test]
    fn knowledge_outcomes_on_a_mixed_store_match_the_block_before_principles_outcomes() {
        let tmp = mixed_arm_store();
        let (section, lines) = build_arm_outcomes(tmp.path(), "knowledge_arm", ARMS, "outcomes");
        let expected = json!({
            "arms": {
                "knowledge": {
                    "cells": 4, "blocked": 1, "reopened": 1, "red_rounds": 1, "with_mistakes": 1,
                    "rates": {"blocked": 0.25, "reopened": 0.25, "red_rounds": 0.25, "with_mistakes": 0.25}
                },
                "holdout": {
                    "cells": 3, "blocked": 0, "reopened": 1, "red_rounds": 0, "with_mistakes": 1,
                    "rates": {"blocked": 0.0, "reopened": 0.333, "red_rounds": 0.0, "with_mistakes": 0.333}
                }
            },
            "unrecorded": 1,
            "min_per_arm": 30,
            "comparable": false
        });
        assert_eq!(section, expected);
        assert_eq!(
            lines,
            vec![
                "outcomes knowledge: 4 cell(s), 1 blocked, 1 reopened, 1 red round(s), 1 with mistakes".to_string(),
                "outcomes holdout: 3 cell(s), 0 blocked, 1 reopened, 0 red round(s), 1 with mistakes".to_string(),
                "outcomes unrecorded: 1 closed cell(s) with no recorded arm".to_string(),
                "outcomes not comparable: each arm needs 30 cells — 26 more knowledge, 27 more holdout".to_string(),
            ]
        );
    }

    #[test]
    fn principles_outcomes_turn_comparable_at_thirty_cells_per_arm() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let mut log = String::new();
        for i in 0..MIN_PER_ARM {
            for arm in PRINCIPLE_ARMS {
                let id = format!("{arm}-{i}");
                log += &arm_row(&id, "knowledge", Some(arm));
                closed_cell(root, &id, json!({}));
            }
        }
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        let (section, lines) = build_principle_outcomes(root);
        assert_eq!(section["comparable"], true, "{section}");
        assert_eq!(section["arms"]["full"]["cells"], MIN_PER_ARM);
        assert_eq!(section["arms"]["summary"]["cells"], MIN_PER_ARM);
        assert!(!lines.iter().any(|l| l.contains("not comparable")), "{lines:?}");
    }

    #[test]
    fn principle_outcomes_keep_the_old_arms_out_of_the_comparison() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let log = arm_row("old-p", "knowledge", Some("principles"))
            + &arm_row("old-h", "knowledge", Some("holdout"))
            + &arm_row("moved", "knowledge", Some("holdout"))
            + &arm_row("moved", "knowledge", Some("summary"))
            + &arm_row("first", "knowledge", Some("none"))
            + &arm_row("first", "knowledge", Some("full"))
            + &arm_row("first", "knowledge", Some("summary"))
            + &arm_row("bare", "knowledge", Some("none"));
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        for id in ["old-p", "old-h", "moved", "first", "bare"] {
            closed_cell(root, id, json!({"blocked_reason": "x"}));
        }
        let (section, lines) = build_principle_outcomes(root);
        assert_eq!(section["arms"]["full"]["cells"], 1, "{section}");
        assert_eq!(section["arms"]["summary"]["cells"], 1, "{section}");
        assert_eq!(section["earlier"], json!({"principles": 1, "holdout": 1}));
        assert_eq!(section["unrecorded"], 1);
        assert!(lines.iter().any(|l| l == "principle outcomes earlier arms, not compared: principles 1 cell(s), holdout 1 cell(s)"), "{lines:?}");
    }

    fn delivery_row(cell: &str, full: &[&str], listed: &[&str]) -> String {
        let row = json!({"source": "prepare", "kind": "cell", "cell": cell, "skills_full": full, "skills_listed": listed});
        format!("{row}\n")
    }

    fn load_row(skill: &str, cell: Option<&str>) -> String {
        let row = json!({"source": "load", "kind": "principle", "skill": skill, "cell": cell});
        format!("{row}\n")
    }

    #[test]
    fn principle_delivery_counts_distinct_cells_for_each_id() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let (a, b) = ("bee-principle-a", "bee-principle-b");
        let log = delivery_row("c1", &[a], &[b])
            + &delivery_row("c1", &[a], &[b])
            + &delivery_row("c2", &[], &[a, b])
            + &delivery_row("c3", &[], &[b])
            + &delivery_row("c3", &[b], &[])
            + &load_row(a, Some("c1"))
            + &load_row(a, Some("c1"))
            + &load_row(a, Some("c2"))
            + &load_row(a, None)
            + &load_row(a, None);
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        closed_cell(root, "c1", json!({"principles_used": [{"slug": a, "changed": "x"}, {"slug": a, "changed": "y"}]}));
        closed_cell(root, "c2", json!({"no_principles_used": true}));
        let (section, lines) = build_principle_delivery(root);
        assert_eq!(
            section["ids"],
            json!([
                {"id": a, "given": 1, "listed": 1, "loaded": 2, "loaded_no_cell": 2, "used": 1},
                {"id": b, "given": 1, "listed": 2, "loaded": 0, "loaded_no_cell": 0, "used": 0},
            ])
        );
        assert_eq!(section["totals"], json!({"given": 2, "listed": 3, "loaded": 2, "loaded_no_cell": 2, "used": 1}));
        assert_eq!(section["never_used"], json!([{"id": b, "given": 1}]));
        assert_eq!(
            lines,
            vec![
                "principle delivery: 2 given in full, 3 listed only, 2 loaded, 1 used (cell and id pairs), 2 load(s) with no cell".to_string(),
                format!("given, never used: {b} — given to 1 cell(s)"),
            ]
        );
    }

    #[test]
    fn principle_delivery_prints_at_most_ten_never_used_principles_and_no_other_skill() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir_all(root.join(".bee").join("logs")).unwrap();
        let ids: Vec<String> = (10..22).map(|i| format!("bee-principle-{i}")).collect();
        let mut full: Vec<&str> = ids.iter().map(String::as_str).collect();
        full.push("other-skill");
        let log = delivery_row("c1", &full, &[]) + &delivery_row("c2", &["bee-principle-21"], &[]);
        std::fs::write(root.join(".bee").join("logs").join("dispatch.jsonl"), log).unwrap();
        let (section, lines) = build_principle_delivery(root);
        assert_eq!(section["ids"].as_array().unwrap().len(), 13, "{section}");
        assert_eq!(section["never_used"].as_array().unwrap().len(), 12, "{section}");
        let named: Vec<&String> = lines.iter().filter(|l| l.starts_with("given, never used: ")).collect();
        assert_eq!(named.len(), 10, "{lines:?}");
        assert_eq!(named[0], "given, never used: bee-principle-21 — given to 2 cell(s)");
        assert!(!lines.iter().any(|l| l.contains("other-skill")), "{lines:?}");
    }

    #[test]
    fn report_knowledge_used_counts_answered_used_none_and_silent() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        closed_cell(
            root,
            "a",
            json!({"knowledge_used": [{"path": "docs/knowledge/patterns/one.md", "changed": "x"}]}),
        );
        closed_cell(root, "b", json!({"knowledge_used": [{"path": "docs/knowledge/patterns/two.md", "changed": "y"}]}));
        closed_cell(root, "c", json!({"no_knowledge_used": true}));
        closed_cell(root, "d", json!({}));
        closed_cell(root, "e", json!({"mistakes": ["m"]}));

        let (section, lines) = build_knowledge_used(root);

        assert_eq!(section["answered"], 3, "{section}");
        assert_eq!(section["used"], 2, "{section}");
        assert_eq!(section["none"], 1, "{section}");
        assert_eq!(section["silent"], 2, "two closed cells answered nothing at all: {section}");
        let concepts = section["concepts"].as_array().unwrap();
        assert_eq!(concepts.len(), 2, "{section}");
        assert_eq!(lines[0], "knowledge used: 3 cell(s) answered (2 used a concept, 1 none), 2 silent");
    }

    #[test]
    fn report_knowledge_used_ranks_concepts_by_uses_then_path() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let used = |path: &str| json!({"knowledge_used": [{"path": path, "changed": "c"}]});
        closed_cell(root, "a", used("docs/knowledge/patterns/b.md"));
        closed_cell(root, "b", used("docs/knowledge/patterns/b.md"));
        closed_cell(root, "c", used("docs/knowledge/areas/z.md"));
        closed_cell(root, "d", used("docs/knowledge/areas/z.md"));
        closed_cell(root, "e", used("docs/knowledge/patterns/a.md"));

        let (section, lines) = build_knowledge_used(root);
        let concepts = section["concepts"].as_array().unwrap();
        let order: Vec<(&str, u64)> = concepts
            .iter()
            .map(|c| (c["path"].as_str().unwrap(), c["uses"].as_u64().unwrap()))
            .collect();
        assert_eq!(
            order,
            vec![
                ("docs/knowledge/areas/z.md", 2),
                ("docs/knowledge/patterns/b.md", 2),
                ("docs/knowledge/patterns/a.md", 1),
            ],
            "uses descending, then path ascending: {section}"
        );
        assert!(lines.contains(&"  2  docs/knowledge/areas/z.md".to_string()), "{lines:?}");
        assert!(lines.contains(&"  1  docs/knowledge/patterns/a.md".to_string()), "{lines:?}");
    }

    #[test]
    fn report_knowledge_used_prints_at_most_ten_concept_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for i in 0..12 {
            closed_cell(root, &format!("c{i}"), json!({"knowledge_used": [{"path": format!("docs/knowledge/patterns/p{i:02}.md"), "changed": "c"}]}));
        }
        let (section, lines) = build_knowledge_used(root);
        assert_eq!(section["concepts"].as_array().unwrap().len(), 12, "the JSON keeps every concept: {section}");
        let concept_lines = lines.iter().filter(|l| l.starts_with("  ") && l.contains("docs/knowledge/")).count();
        assert_eq!(concept_lines, 10, "the text output caps at ten lines: {lines:?}");
    }

    #[test]
    fn report_knowledge_used_names_a_concept_loaded_five_times_with_no_use() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut log = String::new();
        for i in 0..5 {
            log += &prepare_row(&format!("c{i}"), &["docs/knowledge/patterns/never.md"]);
        }
        for i in 0..4 {
            log += &prepare_row(&format!("d{i}"), &["docs/knowledge/patterns/four-only.md"]);
        }
        for i in 0..6 {
            log += &prepare_row(&format!("e{i}"), &["docs/knowledge/patterns/used-it.md"]);
        }
        write_root(root, "logs/dispatch.jsonl", &log);
        closed_cell(root, "e0", json!({"knowledge_used": [{"path": "docs/knowledge/patterns/used-it.md", "changed": "c"}]}));

        let (section, lines) = build_knowledge_used(root);
        let never = section["never_used"].as_array().unwrap();
        assert_eq!(never.len(), 1, "four loads is under the threshold and a used concept never lands here: {section}");
        assert_eq!(never[0]["path"], "docs/knowledge/patterns/never.md");
        assert_eq!(never[0]["loads"], 5);
        assert!(
            lines.contains(&"loaded, never used: docs/knowledge/patterns/never.md — loaded 5 time(s)".to_string()),
            "{lines:?}"
        );
    }

    fn wrong_cell(root: &Path, id: &str, capped_at: &str, entries: Value) {
        closed_cell(root, id, json!({"capped_at": capped_at, "knowledge_wrong": entries}));
    }

    #[test]
    fn report_knowledge_wrong_counts_ranks_and_prints_the_newest_note() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        wrong_cell(root, "a", "2026-11-01T00:00:00Z", json!([{"path": "docs/knowledge/patterns/one.md", "wrong": "old note"}]));
        wrong_cell(root, "b", "2026-11-05T00:00:00Z", json!([
            {"path": "docs/knowledge/patterns/one.md", "wrong": "newest note"},
            {"path": "docs/knowledge/patterns/two.md", "wrong": ""},
        ]));
        wrong_cell(root, "c", "2026-11-09T00:00:00Z", json!([{"path": "docs/knowledge/patterns/one.md", "wrong": ""}]));
        closed_cell(root, "d", json!({}));

        let (section, lines) = build_knowledge_wrong(root);

        assert_eq!(section["cells"], 3, "{section}");
        let concepts = section["concepts"].as_array().unwrap();
        assert_eq!(concepts.len(), 2, "{section}");
        assert_eq!(concepts[0]["path"], "docs/knowledge/patterns/one.md");
        assert_eq!(concepts[0]["wrong_count"], 3);
        assert_eq!(concepts[0]["notes"], json!(["old note", "newest note"]));
        assert_eq!(concepts[1]["wrong_count"], 1);
        assert_eq!(concepts[1]["notes"], json!([]));
        assert_eq!(
            lines,
            vec![
                "reported wrong: 2 concept(s) in 3 cell(s)".to_string(),
                "  3  docs/knowledge/patterns/one.md".to_string(),
                "      newest note".to_string(),
                "  1  docs/knowledge/patterns/two.md".to_string(),
            ]
        );
    }

    #[test]
    fn report_knowledge_wrong_breaks_ties_by_path_and_cuts_a_long_note() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let long = "x".repeat(200);
        wrong_cell(root, "a", "2026-11-01T00:00:00Z", json!([{"path": "docs/knowledge/patterns/b.md", "wrong": long}]));
        wrong_cell(root, "b", "2026-11-02T00:00:00Z", json!([{"path": "docs/knowledge/patterns/a.md", "wrong": "short"}]));

        let (_section, lines) = build_knowledge_wrong(root);

        assert_eq!(lines[1], "  1  docs/knowledge/patterns/a.md");
        assert_eq!(lines[3], "  1  docs/knowledge/patterns/b.md");
        assert_eq!(lines[4], format!("      {}", "x".repeat(120)));
    }

    #[test]
    fn report_knowledge_wrong_prints_at_most_ten_concepts() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for i in 0..12 {
            wrong_cell(root, &format!("c{i}"), "2026-11-01T00:00:00Z", json!([{"path": format!("docs/knowledge/patterns/p{i:02}.md"), "wrong": ""}]));
        }

        let (section, lines) = build_knowledge_wrong(root);

        assert_eq!(lines[0], "reported wrong: 12 concept(s) in 12 cell(s)");
        assert_eq!(lines.len(), 11, "{lines:?}");
        assert_eq!(section["concepts"].as_array().unwrap().len(), 12);
    }

    #[test]
    fn report_knowledge_wrong_over_an_empty_root_is_a_zero_header() {
        let tmp = tempfile::tempdir().unwrap();
        let (section, lines) = build_knowledge_wrong(tmp.path());
        assert_eq!(lines, vec!["reported wrong: 0 concept(s) in 0 cell(s)".to_string()]);
        assert_eq!(section["cells"], 0);
        assert_eq!(section["concepts"], json!([]));
    }

    #[test]
    fn report_knowledge_used_loaded_list_holds_a_used_concept_with_its_load_count() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut log = String::new();
        for i in 0..3 {
            log += &prepare_row(&format!("u{i}"), &["docs/knowledge/patterns/used-it.md"]);
        }
        log += &prepare_row("v0", &["docs/knowledge/patterns/once.md", "packages/x.rs"]);
        write_root(root, "logs/dispatch.jsonl", &log);
        closed_cell(root, "u0", json!({"knowledge_used": [{"path": "docs/knowledge/patterns/used-it.md", "changed": "c"}]}));

        let (section, lines) = build_knowledge_used(root);

        assert_eq!(
            section["loaded"],
            json!([
                {"path": "docs/knowledge/patterns/used-it.md", "loads": 3},
                {"path": "docs/knowledge/patterns/once.md", "loads": 1},
            ])
        );
        assert_eq!(section["never_used"], json!([]));
        assert_eq!(lines.len(), 2, "{lines:?}");
    }

    #[test]
    fn report_knowledge_used_ignores_non_cell_prepare_rows_and_code_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let advisor = json!({
            "source": "prepare",
            "kind": "advisor",
            "feature": "demo",
            "learned_context": ["docs/knowledge/patterns/advisor-only.md"],
        });
        let mut log = format!("{advisor}\n");
        for i in 0..5 {
            log += &format!(
                "{}\n",
                json!({
                    "source": "prepare",
                    "kind": "cell",
                    "cell": format!("c{i}"),
                    "learned_context": ["docs/knowledge/patterns/listed.md", "packages/bee/src/x.rs"],
                })
            );
        }
        write_root(root, "logs/dispatch.jsonl", &log);

        let (section, _lines) = build_knowledge_used(root);
        let never: Vec<&str> = section["never_used"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["path"].as_str().unwrap())
            .collect();
        assert_eq!(never, vec!["docs/knowledge/patterns/listed.md"], "only docs/knowledge paths from cell prepare rows count: {section}");
    }

    #[test]
    fn report_knowledge_used_sorts_never_used_by_loads_then_path() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let mut log = String::new();
        for i in 0..5 {
            log += &prepare_row(&format!("a{i}"), &["docs/knowledge/patterns/rare.md", "docs/knowledge/patterns/common.md"]);
        }
        for i in 0..4 {
            log += &prepare_row(&format!("b{i}"), &["docs/knowledge/patterns/rare.md"]);
        }
        write_root(root, "logs/dispatch.jsonl", &log);

        let (section, lines) = build_knowledge_used(root);
        let never: Vec<&str> = section["never_used"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["path"].as_str().unwrap())
            .collect();
        assert_eq!(
            never,
            vec!["docs/knowledge/patterns/rare.md", "docs/knowledge/patterns/common.md"],
            "loads descending (9 before 5): {section}"
        );
        let first_never = lines.iter().position(|l| l.starts_with("loaded, never used: docs/knowledge/patterns/rare.md"));
        let second_never = lines.iter().position(|l| l.starts_with("loaded, never used: docs/knowledge/patterns/common.md"));
        assert!(first_never < second_never, "{lines:?}");
    }

    #[test]
    fn report_knowledge_used_over_an_empty_root_is_a_zero_line_and_no_findings() {
        let tmp = tempfile::tempdir().unwrap();
        let (section, lines) = build_knowledge_used(tmp.path());
        assert_eq!(section["answered"], 0);
        assert_eq!(section["silent"], 0);
        assert!(section["concepts"].as_array().unwrap().is_empty());
        assert!(section["never_used"].as_array().unwrap().is_empty());
        assert_eq!(lines, vec!["knowledge used: 0 cell(s) answered (0 used a concept, 0 none), 0 silent".to_string()]);
    }

    fn report_root_snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
            entries.sort();
            for p in entries {
                if p.is_dir() {
                    walk(&p, out);
                } else {
                    out.push((p.clone(), std::fs::read(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, &mut out);
        out
    }

    fn report_root_store() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".bee")).unwrap();
        std::fs::write(tmp.path().join(".bee/onboarding.json"), "{}").unwrap();
        tmp
    }

    struct ReportRootCwd {
        _lock: std::sync::MutexGuard<'static, ()>,
        orig: PathBuf,
    }

    impl ReportRootCwd {
        fn enter(path: &Path) -> Self {
            let lock = crate::verbs::drivers::TEST_CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let orig = std::env::current_dir().unwrap();
            std::env::set_current_dir(path).unwrap();
            Self { _lock: lock, orig }
        }
    }

    impl Drop for ReportRootCwd {
        fn drop(&mut self) {
            let _ = std::env::set_current_dir(&self.orig);
        }
    }

    #[test]
    fn report_root_measures_the_target_store_not_the_cwd_store() {
        let cwd_store = report_root_store();
        let target = report_root_store();
        write(
            &target.path().join("docs").join("knowledge"),
            "patterns/sig.md",
            &critical_pattern("Signature thing", "2026-08-05", Some("stale-installed-binary")),
        );
        let _cwd = ReportRootCwd::enter(cwd_store.path());
        let GPre::Go(ctx) = g_prelude_at("knowledge report", true, true, Instant::now(), Some(target.path())).unwrap() else {
            panic!("target did not resolve");
        };
        assert_eq!(
            dunce::canonicalize(&ctx.root).unwrap_or_else(|_| ctx.root.clone()),
            dunce::canonicalize(target.path()).unwrap_or_else(|_| target.path().to_path_buf())
        );
        let concepts = collect_concepts(&bundle_dir(&ctx.root).unwrap()).unwrap();
        let (measured, unmeasured, _, _) = build_report(&ctx.root, &concepts);
        assert_eq!(measured.len(), 1);
        assert!(unmeasured.is_empty());
        let GPre::Go(here) = g_prelude_at("knowledge report", true, true, Instant::now(), None).unwrap() else {
            panic!("cwd did not resolve");
        };
        assert!(collect_concepts(&bundle_dir(&here.root).unwrap()).unwrap().is_empty());
    }

    #[test]
    fn report_root_accepts_the_bee_directory_of_a_store() {
        let cwd_store = report_root_store();
        let target = report_root_store();
        let _cwd = ReportRootCwd::enter(cwd_store.path());
        let inside = target.path().join(".bee");
        let GPre::Go(ctx) = g_prelude_at("knowledge report", true, true, Instant::now(), Some(&inside)).unwrap() else {
            panic!(".bee did not resolve");
        };
        assert_eq!(ctx.root.file_name(), target.path().file_name());
    }

    #[test]
    fn report_root_outside_a_store_exits_with_the_no_root_error() {
        let cwd_store = report_root_store();
        let bare = tempfile::tempdir().unwrap();
        let _cwd = ReportRootCwd::enter(cwd_store.path());
        let (flags, json) = parse_flags(&["--root", bare.path().to_str().unwrap(), "--json"]).unwrap();
        assert_eq!(run_report(flags, json, json, Instant::now()), Some(ExitCode::FAILURE));
        assert!(!bare.path().join(".bee").exists());
    }

    #[test]
    fn report_root_leaves_every_byte_of_the_target_store_alone() {
        let cwd_store = report_root_store();
        let target = report_root_store();
        write(
            &target.path().join("docs").join("knowledge"),
            "patterns/sig.md",
            &critical_pattern("Signature thing", "2026-08-05", Some("stale-installed-binary")),
        );
        let before = report_root_snapshot(target.path());
        let _cwd = ReportRootCwd::enter(cwd_store.path());
        let (flags, json) = parse_flags(&["--root", target.path().to_str().unwrap(), "--json"]).unwrap();
        assert_eq!(run_report(flags, json, json, Instant::now()), Some(ExitCode::SUCCESS));
        assert_eq!(report_root_snapshot(target.path()), before);
        assert!(cwd_store.path().join(".bee/logs/timings.jsonl").exists());
    }

    #[test]
    fn report_upkeep_line_names_the_due_reasons_or_says_not_due() {
        let (tmp, dir) = bundle();
        write(&dir, "index.md", "# Index\n");
        let codes = crate::verbs::upkeep_group::knowledge_due_codes(tmp.path());
        assert_eq!(upkeep_line(codes.as_deref()), "upkeep: due — never_run");
        write_root(
            tmp.path(),
            "audit.jsonl",
            "{\"id\":\"x\",\"ts\":\"2999-01-01T00:00:00.000Z\",\"kind\":\"knowledge-upkeep\",\"feature\":\"upkeep\",\"note\":\"clean — ok\",\"source\":\"test\"}\n",
        );
        let codes = crate::verbs::upkeep_group::knowledge_due_codes(tmp.path());
        assert_eq!(upkeep_line(codes.as_deref()), "upkeep: not due");
    }
}
