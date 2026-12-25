// state — the state-layer reads `status --brief` needs (read_state /
// read_config / bypass_level / ship_visibility).
//
// Every read here is infallible and total:
//
//   * corrupt JSON — `fsutil::warn_corrupt_json` logs a warning and the read
//     falls back to defaults.
//   * a non-object `approved_gates` — `spread_gates` (D2,
//     docs/history/js-parity-cleanup/CONTEXT.md) merges only for the object
//     shape; every other shape falls back to defaults, so no input shape is
//     left without an answer.

use crate::fsutil::{read_json, warn_corrupt_json, ReadJson};
use crate::jsjson;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub fn state_path(root: &Path) -> PathBuf {
    root.join(".bee").join("state.json")
}

fn default_gates() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("context".into(), Value::Bool(false));
    m.insert("shape".into(), Value::Bool(false));
    m.insert("execution".into(), Value::Bool(false));
    m.insert("review".into(), Value::Bool(false));
    // uat-gate-before-merge D1: the uat gate sits between execution-complete
    // and `bee worktree merge`; never bypass-approved (see set_gate.rs's
    // --actor auto refusal for --name uat).
    m.insert("uat".into(), Value::Bool(false));
    m
}

pub const GATE_NAMES: [&str; 5] = ["context", "shape", "execution", "review", "uat"];

/// The slice of readState() that buildStatusBrief consumes.
pub struct BriefState {
    pub phase: Value,
    pub feature: Value,
    pub mode: Value,
    pub gates: Map<String, Value>,
    pub route: Value,
}

pub fn read_state_brief(root: &Path) -> BriefState {
    let state_file = state_path(root);
    let file_state = match read_json(&state_file) {
        ReadJson::Missing => None,
        // readJson(state.json, null) warned and returned null; the caller then
        // fell through to defaultState(). Same shape, our wording.
        ReadJson::Corrupt => {
            warn_corrupt_json(&state_file);
            None
        }
        ReadJson::Parsed(v) => match v {
            Value::Object(m) => Some(m),
            _ => None, // non-object parses fall back to defaultState(), silently
        },
    };

    let default_phase = json!("idle");
    let Some(state) = file_state else {
        return BriefState {
            phase: default_phase,
            feature: Value::Null,
            mode: Value::Null,
            gates: default_gates(),
            route: Value::Null,
        };
    };

    // { ...defaultState(), ...state } — file value wins whenever the KEY is
    // present, even when the value is null.
    let pick = |key: &str, default: Value| -> Value {
        state.get(key).cloned().unwrap_or(default)
    };

    // approved_gates: an object merges its keys over the defaults; every
    // other shape (missing/null/bool/number/string/array) falls back to the
    // defaults (D2, docs/history/js-parity-cleanup/CONTEXT.md).
    let gates = spread_gates(state.get("approved_gates"));

    // coerceLegacyPhase: 'validating' -> 'planning' (D13).
    let mut phase = pick("phase", default_phase);
    if phase == json!("validating") {
        phase = json!("planning");
    }

    BriefState {
        phase,
        feature: pick("feature", Value::Null),
        mode: pick("mode", Value::Null),
        gates,
        route: match state.get("route") {
            // state.route ?? null — null/undefined both land on null.
            None | Some(Value::Null) => Value::Null,
            Some(v) => v.clone(),
        },
    }
}

/// Rust-native gate merge (D2, docs/history/js-parity-cleanup/CONTEXT.md):
/// `approved_gates` merges over the defaults only when it is a JSON object —
/// its keys win, in insertion order. EVERY other shape (missing, null, bool,
/// number, string, array) yields the defaults untouched.
///
/// This replaces two diverging JS-spread emulations: one that char/index-keyed
/// strings and arrays, and one that bailed to a Node delegate that no longer
/// exists. Neither the Rust store nor a legitimate writer ever produces a
/// non-object `approved_gates`; a hand-corrupted state.json holding one used
/// to surface char/index-indexed gate keys and now reads as defaults instead
/// — a deliberate, logged behavior change, not a compatibility gap.
pub(crate) fn spread_gates(value: Option<&Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(overlay)) => {
            let mut merged = default_gates();
            for (k, v) in overlay {
                merged.insert(k.clone(), v.clone());
            }
            merged
        }
        _ => default_gates(),
    }
}

// ── config (gate_bypass / ship_visibility slice of readConfig) ─────────────

/// Overlay wins; plain objects merge recursively; arrays replace wholesale;
/// scalars replace.
/// (pub(crate): hooks/compaction.rs's fail-open config-read twin needs the
/// SAME merge, and a second copy of it would be a second answer to "which
/// value wins".)
pub(crate) fn merge_config_overlay(base: &Value, overlay: &Value) -> Value {
    match overlay {
        Value::Array(items) => Value::Array(items.clone()),
        Value::Object(over) => {
            let base_obj = match base {
                Value::Object(m) => m.clone(),
                _ => Map::new(),
            };
            let mut out = base_obj.clone();
            for (key, value) in over {
                let merged = match (base_obj.get(key), value) {
                    (Some(b @ Value::Object(_)), Value::Object(_)) => merge_config_overlay(b, value),
                    _ => match value {
                        Value::Array(items) => Value::Array(items.clone()),
                        other => other.clone(),
                    },
                };
                out.insert(key.clone(), merged);
            }
            Value::Object(out)
        }
        _ => base.clone(),
    }
}

pub fn read_config_raw(root: &Path) -> Map<String, Value> {
    let mut merged = crate::config_layers::read_merged(root, crate::config_layers::CorruptPolicy::Strict);
    merged.shift_remove("advisor");
    crate::verbs::drivers::fold_team_key(&mut merged);
    merged
}

pub fn read_config_value(root: &Path) -> Value {
    Value::Object(read_config_raw(root))
}

/// hookEnabled: `config.hooks[name] !== false` over merged tracked+overlay
/// config — enabled unless the file explicitly carries `false` (unknown
/// names default enabled; DEFAULT_HOOKS are all true, so the merge with
/// defaults never changes this predicate).
pub fn hook_enabled(root: &Path, name: &str) -> bool {
    let config = read_config_raw(root);
    !matches!(
        config.get("hooks").and_then(|h| h.get(name)),
        Some(Value::Bool(false))
    )
}

pub fn bypass_level(config: &Map<String, Value>) -> &'static str {
    match config.get("gate_bypass") {
        Some(Value::String(s)) if s == "total" => "total",
        Some(Value::String(s)) if s == "full" => "full",
        Some(Value::Bool(true)) => "normal",
        Some(Value::String(s)) if s == "on" || s == "normal" => "normal",
        _ => "off",
    }
}

/// shipVisibility: 'off'/'draft-pr' pass; absent/null silently 'off'; any
/// other value warns to stderr (byte-identical line) and normalizes to 'off'.
pub fn ship_visibility(config: &Map<String, Value>) -> String {
    match config.get("ship_visibility") {
        None | Some(Value::Null) => "off".to_string(),
        Some(Value::String(s)) if s == "off" || s == "draft-pr" => s.clone(),
        Some(other) => {
            eprintln!(
                "config: unrecognized ship_visibility \"{}\" in .bee/config.json — normalized to \"off\". Allowed: off, draft-pr.",
                jsjson::js_to_string(other)
            );
            "off".to_string()
        }
    }
}

/// docViewerPrefix (decision 4205835b, docs/history/doc-viewer-links/plan.md):
/// opt-in mdview URL prefix. `doc_viewer.base_url` + `doc_viewer.project`
/// join as `<base>/p/<project>` — mdview's own URL layout, so an agent that
/// has this prefix can turn a repo-relative doc path into a link the user
/// can click instead of a bare path.
///
/// Absent key => None, silent: that IS the default, not a mistake. A key
/// that LOOKS configured but is missing a field, holds an empty field after
/// trimming, or is the wrong shape => None PLUS one stderr line naming the
/// key (the same shape `ship_visibility` uses above for an unrecognized
/// value) — a half-set key that quietly does nothing is the trap worth
/// warning about.
pub fn doc_viewer_prefix(config: &Map<String, Value>) -> Option<String> {
    let obj = match config.get("doc_viewer") {
        None => return None,
        Some(Value::Object(m)) => m,
        Some(_) => return warn_half_set_doc_viewer(),
    };
    let (base_url, project) = match (obj.get("base_url"), obj.get("project")) {
        (Some(Value::String(b)), Some(Value::String(p))) => (b, p),
        _ => return warn_half_set_doc_viewer(),
    };
    // One trailing slash off base_url (a doubled slash is left to the
    // author to notice); every surrounding slash off project, since a
    // leading OR trailing one would double up against the joined `/p/`.
    let base = base_url.strip_suffix('/').unwrap_or(base_url);
    let project = project.trim_matches('/');
    if base.is_empty() || project.is_empty() {
        return warn_half_set_doc_viewer();
    }
    Some(format!("{base}/p/{project}"))
}

fn warn_half_set_doc_viewer() -> Option<String> {
    eprintln!(
        "config: doc_viewer is set but incomplete in .bee/config.json — base_url and project must both be non-empty strings; doc links disabled."
    );
    None
}

/// Capture-queue pressure threshold (U3, docs/history/knowledge-usable/CONTEXT.md):
/// the count and age past which the session-close capture-queue nudge and
/// `bee close`'s capture-queue door escalate their wording to name the
/// breach — never a hard block anywhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaptureQueueThreshold {
    pub count: u64,
    pub days: f64,
}

pub const DEFAULT_CAPTURE_QUEUE_THRESHOLD: CaptureQueueThreshold =
    CaptureQueueThreshold { count: 5, days: 7.0 };

/// captureQueueThreshold: config key `capture_queue_threshold` in
/// .bee/config.json, shape `{count, days}` (either field may be omitted;
/// its own default fills in). Absent key or null => the default, silent —
/// that IS the default. A present value that is not an object, or a
/// present `count`/`days` that is not a non-negative number, is refused as
/// a WHOLE (the pair falls back to the default together, not field by
/// field) plus one stderr warning naming the key — the same
/// warn-and-fallback shape `ship_visibility`/`doc_viewer_prefix` use above.
pub fn capture_queue_threshold(config: &Map<String, Value>) -> CaptureQueueThreshold {
    let obj = match config.get("capture_queue_threshold") {
        None | Some(Value::Null) => return DEFAULT_CAPTURE_QUEUE_THRESHOLD,
        Some(Value::Object(m)) => m,
        Some(_) => return warn_malformed_capture_queue_threshold(),
    };
    let non_negative = |v: Option<&Value>, default: f64| -> Option<f64> {
        match v {
            None | Some(Value::Null) => Some(default),
            Some(Value::Number(n)) => n.as_f64().filter(|f| *f >= 0.0),
            _ => None,
        }
    };
    let count = non_negative(obj.get("count"), DEFAULT_CAPTURE_QUEUE_THRESHOLD.count as f64);
    let days = non_negative(obj.get("days"), DEFAULT_CAPTURE_QUEUE_THRESHOLD.days);
    match (count, days) {
        (Some(count), Some(days)) => CaptureQueueThreshold { count: count as u64, days },
        _ => warn_malformed_capture_queue_threshold(),
    }
}

fn warn_malformed_capture_queue_threshold() -> CaptureQueueThreshold {
    eprintln!(
        "config: capture_queue_threshold in .bee/config.json must be an object {{count, days}} \
with non-negative numbers — ignoring it and using the default (count: 5, days: 7)."
    );
    DEFAULT_CAPTURE_QUEUE_THRESHOLD
}
