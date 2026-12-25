// bee capture — native port of the capture verb group (bee.mjs
// handleCaptureAdd/List/Flush/Count + lib/capture.mjs).
//
// Verbs served natively (exact argv shapes only — see each probe):
//   capture count [--json]
//   capture list  [--json]
//   capture add   --outcome <v> [--did <v>] [--area <v>] [--files <v>]
//                 [--lane <v>] [--source <v>] [--skill-answer <v>] [--json]
//   capture flush --id <v> [--into <v>] [--json]
// Nothing in this group is left permanently delegated; within the accepted
// shapes, ALL refusal/error paths still delegate to Node (missing/empty
// required flags, whitespace-only outcome, lane=high-risk, secret/injection
// pattern hits, unknown flush id) so the byte-exact error text stays Node's.
//
// Additional delegation triggers (None before any output/write):
//   - linked-worktree roots, corrupt manifest-hash cache
//   - stub/flush ids that are objects/arrays (JS Set identity semantics)
//   - `capture list` when any pending stub can't be re-emitted byte-exactly:
//     numbers outside the JS round-trip guard, a truthy non-array dids/files
//     (Node would throw .join on them), or an `at` outside the sortable-safe
//     ISO shape (Node sorts with localeCompare; same-shape ISO strings are
//     the provably-identical subset).
//
// DIVERGENCE NOTES (documented, unreachable-different for real bee data):
//   - stub ids come from a SHA-256/OS-entropy generator, not crypto.randomUUID
//     (format-identical v4; the draw is random on both runtimes).
//   - pendingCaptureStubs sorts with localeCompare; natively stubs sort by
//     byte order, guarded by the ISO-shape check above.

use super::feedback::{
    emit_success, has_injection, has_secret, iso_sortable, js_trim, js_truthy, now_iso,
    parse_shape, random_uuid_v4, read_jsonl, require_flag, value_js_safe, ParsedArgs,
};
use crate::fsutil::append_jsonl;
use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_any as resolve_store_root, Roots};
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

fn queue_path(root: &Path) -> PathBuf {
    root.join(".bee").join("capture-queue.jsonl")
}

/// pendingCaptureStubs (lib/capture.mjs): stub events minus flushed ids.
/// None => delegate (an id whose JS Set semantics — object identity — a
/// serialized key can't reproduce).
///
/// CUTOVER (2026-08-01): a queue row only V8's JSON.parse could read (a lone
/// surrogate escape, ...) used to delegate the whole command. read_jsonl now
/// skips it, which is precisely what lib/fsutil.mjs readJsonl did with every
/// other corrupt line — the queue is read fail-open either way.
fn pending_stubs(root: &Path) -> Option<Vec<Value>> {
    let read = read_jsonl(&queue_path(root));
    // JS Set.has uses SameValueZero: strings/numbers/bools compare by value
    // (the compact-serialized key reproduces that exactly); objects/arrays
    // compare by identity, which serialization can NOT reproduce — delegate.
    let mut flushed: Vec<String> = Vec::new();
    let mut stubs: Vec<Value> = Vec::new();
    for event in &read.rows {
        let Value::Object(m) = event else { continue };
        let id = m.get("id");
        let id_truthy = id.map(js_truthy).unwrap_or(false);
        let kind = m.get("kind").and_then(Value::as_str);
        if kind == Some("flush") && id_truthy {
            let id = id.unwrap();
            if matches!(id, Value::Object(_) | Value::Array(_)) {
                return None;
            }
            flushed.push(jsjson::stringify(id));
        } else if kind == Some("stub") && id_truthy {
            if matches!(id.unwrap(), Value::Object(_) | Value::Array(_)) {
                return None;
            }
            stubs.push(event.clone());
        }
    }
    Some(
        stubs
            .into_iter()
            .filter(|s| {
                let key = jsjson::stringify(s.get("id").unwrap_or(&Value::Null));
                !flushed.contains(&key)
            })
            .collect(),
    )
}

/// The pending list in emission order (sorted by `at`). None => delegate
/// (non-sortable-safe `at` values — Node uses localeCompare).
fn pending_sorted(root: &Path) -> Option<Vec<Value>> {
    let mut stubs = pending_stubs(root)?;
    for stub in &stubs {
        let at = stub.get("at").map(jsjson::js_to_string).unwrap_or_else(|| "undefined".into());
        if !iso_sortable(&at) {
            return None;
        }
    }
    // Stable sort == JS Array.prototype.sort stability (spec since ES2019).
    stubs.sort_by(|a, b| {
        let ka = a.get("at").map(jsjson::js_to_string).unwrap_or_default();
        let kb = b.get("at").map(jsjson::js_to_string).unwrap_or_default();
        ka.cmp(&kb)
    });
    Some(stubs)
}

/// JS template-literal coercion for a possibly-absent field.
fn coerce_field(stub: &Value, name: &str) -> String {
    match stub.get(name) {
        Some(v) => jsjson::js_to_string(v),
        None => "undefined".to_string(),
    }
}

/// Array.prototype.join(', ') — null elements render empty (undefined can't
/// appear in parsed JSON).
fn join_list(items: &[Value]) -> String {
    items
        .iter()
        .map(|v| match v {
            Value::Null => String::new(),
            other => jsjson::js_to_string(other),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A truthy dids/files that is not an array would make Node throw on .join —
/// delegate those. Returns the array when the field should render.
fn renderable_list<'a>(stub: &'a Value, name: &str) -> Result<Option<&'a Vec<Value>>, ()> {
    match stub.get(name) {
        None => Ok(None),
        Some(v) if !js_truthy(v) => Ok(None),
        Some(Value::Array(a)) => Ok(if a.is_empty() { None } else { Some(a) }),
        Some(_) => Err(()),
    }
}

/// formatCaptureStub (bee.mjs). Err(()) => delegate.
fn format_stub(stub: &Value) -> Result<String, ()> {
    let marker = if stub.get("source").and_then(Value::as_str) == Some("mined") {
        " [mined]"
    } else {
        ""
    };
    let mut parts = vec![format!(
        "[{}] {}{marker} (id {})",
        coerce_field(stub, "at"),
        coerce_field(stub, "outcome"),
        coerce_field(stub, "id"),
    )];
    if let Some(dids) = renderable_list(stub, "dids")? {
        parts.push(format!("  decisions: {}", join_list(dids)));
    }
    if stub.get("area").map(js_truthy).unwrap_or(false) {
        parts.push(format!("  area: {}", coerce_field(stub, "area")));
    }
    if let Some(files) = renderable_list(stub, "files")? {
        parts.push(format!("  files: {}", join_list(files)));
    }
    if stub.get("source").map(js_truthy).unwrap_or(false) {
        parts.push(format!("  source: {}", coerce_field(stub, "source")));
    }
    Ok(parts.join("\n"))
}

/// normalizeList (lib/capture.mjs) for the string branch.
fn normalize_list(value: Option<&str>) -> Vec<String> {
    match value {
        Some(s) if !js_trim(s).is_empty() => s
            .split(',')
            .map(js_trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

struct Ctx {
    root: PathBuf,
    drift: crate::registry::Drift,
}

/// Root + manifest-drift preamble shared by all four verbs. Err(code) is the
/// no-root exit; Ok(None) delegates.
fn preamble(cmd: &str, pre_json: bool, t0: Instant) -> Result<Option<Ctx>, ExitCode> {
    let Ok(cwd) = std::env::current_dir() else { return Ok(None) };
    let root = match resolve_store_root(&cwd) {
        Roots::Ordinary(r) => r,
        Roots::Unsupported(why) => {
            return Err(emit_unsupported_root(&cwd, cmd, pre_json, t0, &why))
        }
        Roots::None => return Err(emit_no_root_error(&cwd, cmd, pre_json, t0)),
    };
    let drift = check_manifest_drift(&root);
    Ok(Some(Ctx { root, drift }))
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "capture" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let rest = &args[2..];
    match verb {
        "count" => run_count(parse_shape(rest, &[])?, t0),
        "list" => run_list(parse_shape(rest, &[])?, t0),
        "add" => run_add(
            parse_shape(
                rest,
                &["outcome", "did", "area", "files", "lane", "source", "skill-answer"],
            )?,
            t0,
        ),
        "flush" => run_flush(parse_shape(rest, &["id", "into"])?, t0),
        _ => None,
    }
}

fn run_count(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let ctx = match preamble("capture count", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let count = pending_stubs(&ctx.root)?.len();
    let mut result = Map::new();
    result.insert("count".into(), Value::from(count));
    let text = format!("{count} pending capture stub(s).");
    Some(emit_success(&ctx.root, "capture count", parsed.json, &ctx.drift, &Value::Object(result), &text, t0))
}

fn run_list(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let ctx = match preamble("capture list", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let stubs = pending_sorted(&ctx.root)?;
    // Byte-exact re-emission guard for rows read from disk.
    if !stubs.iter().all(value_js_safe) {
        return None;
    }
    let mut lines = Vec::new();
    for stub in &stubs {
        match format_stub(stub) {
            Ok(line) => lines.push(line),
            Err(()) => return None,
        }
    }
    let text = if lines.is_empty() {
        "Capture queue is empty.".to_string()
    } else {
        lines.join("\n")
    };
    let mut result = Map::new();
    result.insert("count".into(), Value::from(stubs.len()));
    result.insert("stubs".into(), Value::Array(stubs));
    Some(emit_success(&ctx.root, "capture list", parsed.json, &ctx.drift, &Value::Object(result), &text, t0))
}

/// The skill answer a stub owes its area — knowledge-one-home D4 item 5
/// (rule: workflow-state-capture-skill-answer). An area that owns a skill cannot settle
/// anything without the skill either changing or being named as unchanged, so a
/// stub filed against such an area must SAY which — the queue is where that
/// answer is still cheap to give. Returns the refusal text, or None when the
/// stub is free to queue: no `--area` at all, an area the ownership map does
/// not know, an area whose `owns.skills` is empty, or an answer already given.
/// `skill_answer` arrives trimmed, so a blank flag reads as absent.
fn skill_answer_refusal(
    root: &Path,
    area: Option<&str>,
    skill_answer: Option<&str>,
) -> Option<String> {
    if skill_answer.is_some() {
        return None;
    }
    let area = area?;
    let ownership = crate::verbs::knowledge::load_ownership(root);
    let owned = ownership.areas.get(area)?;
    if owned.skills.is_empty() {
        return None;
    }
    Some(format!(
        "bee capture add: area \"{area}\" owns skill(s) {} — a capture stub for a \
         skill-owning area must answer whether the skill changed. FIX: pass \
         --skill-answer \"changed: <skill path>\" or --skill-answer \"not: <why>\".",
        owned.skills.join(", ")
    ))
}

fn run_add(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    // ── pure-argv validation first (bee.mjs handleCaptureAdd +
    // lib/capture.mjs addCaptureStub) — every refusal delegates. ────────────
    let outcome_raw = require_flag(&parsed, "outcome")?; // missing/'' -> Node error
    let outcome = js_trim(outcome_raw);
    if outcome.is_empty() {
        return None; // addCaptureStub: outcome text is required
    }
    // `flags.x ? String(flags.x) : null` — '' is falsy.
    let opt = |name: &str| parsed.flags.get(name).filter(|v| !v.is_empty()).map(|v| v.as_str());
    let lane_raw = opt("lane");
    if lane_raw == Some("high-risk") {
        return None; // high-risk settlements never queue — Node's refusal
    }
    if has_secret(outcome) || has_injection(outcome) {
        return None; // assertSafeContent('outcome') — Node's refusal text
    }
    let area = opt("area").map(js_trim).filter(|a| !a.is_empty());
    if let Some(area) = area
        && (has_secret(area) || has_injection(area)) {
            return None; // assertSafeContent('area')
        }
    let dids = normalize_list(opt("did"));
    let files = normalize_list(opt("files"));
    let lane = lane_raw.map(js_trim).filter(|l| !l.is_empty());
    let source = opt("source").map(js_trim).filter(|s| !s.is_empty());
    let skill_answer = opt("skill-answer").map(js_trim).filter(|s| !s.is_empty());

    let ctx = match preamble("capture add", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };

    // D4 item 5: the stub owes a skill answer when its area owns a skill.
    if let Some(msg) = skill_answer_refusal(&ctx.root, area, skill_answer) {
        return Some(crate::verbs::feedback::emit_error(
            &ctx.root,
            "capture add",
            parsed.json,
            &msg,
            t0,
        ));
    }

    // Stub key order: kind, id, at, outcome, dids, area, files, lane[, source]
    // [, skill_answer].
    let mut stub = Map::new();
    stub.insert("kind".into(), Value::String("stub".into()));
    stub.insert("id".into(), Value::String(random_uuid_v4()));
    stub.insert("at".into(), Value::String(now_iso()));
    stub.insert("outcome".into(), Value::String(outcome.to_string()));
    stub.insert("dids".into(), Value::Array(dids.into_iter().map(Value::String).collect()));
    stub.insert("area".into(), area.map(|a| Value::String(a.to_string())).unwrap_or(Value::Null));
    stub.insert("files".into(), Value::Array(files.into_iter().map(Value::String).collect()));
    stub.insert("lane".into(), lane.map(|l| Value::String(l.to_string())).unwrap_or(Value::Null));
    if let Some(source) = source {
        stub.insert("source".into(), Value::String(source.to_string()));
    }
    if let Some(skill_answer) = skill_answer {
        stub.insert("skill_answer".into(), Value::String(skill_answer.to_string()));
    }
    let stub = Value::Object(stub);
    // Append failure: no line was written — delegate so Node owns the error.
    if append_jsonl(&queue_path(&ctx.root), &stub).is_err() {
        return None;
    }
    let id = stub.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
    let text = format!(
        "Queued capture stub {id}. Flush via bee-capturing at wrap-up, before compact/clear, or next session (decision 0017)."
    );
    Some(emit_success(&ctx.root, "capture add", parsed.json, &ctx.drift, &stub, &text, t0))
}

fn run_flush(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let id_raw = require_flag(&parsed, "id")?; // missing/'' -> Node error
    let id = js_trim(id_raw);
    if id.is_empty() {
        return None; // flushCaptureStub: stub id is required
    }
    let into = parsed
        .flags
        .get("into")
        .filter(|v| !v.is_empty()) // `flags.into ? String(flags.into) : null`
        .map(|v| js_trim(v))
        .filter(|v| !v.is_empty());

    let ctx = match preamble("capture flush", parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let pending = pending_stubs(&ctx.root)?;
    let found = pending
        .iter()
        .any(|s| s.get("id").and_then(Value::as_str) == Some(id));
    if !found {
        // CUTOVER FIX: this used to `return None` so Node could own the
        // refusal bytes. With Node gone that returned the caller to the
        // dispatcher's end-of-line, which answers "this command does not
        // exist" — for the everyday case of a stub id that has already been
        // flushed. A missing target is the VERB's error, and it says so.
        let msg = format!(
            "bee capture flush: no pending capture stub with id {id}. \
             FIX: `bee capture list --json` lists the ids still pending."
        );
        return Some(crate::verbs::feedback::emit_error(
            &ctx.root,
            "capture flush",
            parsed.json,
            &msg,
            t0,
        ));
    }

    // Record key order: kind, id, at, into.
    let mut record = Map::new();
    record.insert("kind".into(), Value::String("flush".into()));
    record.insert("id".into(), Value::String(id.to_string()));
    record.insert("at".into(), Value::String(now_iso()));
    record.insert(
        "into".into(),
        into.map(|v| Value::String(v.to_string())).unwrap_or(Value::Null),
    );
    let record = Value::Object(record);
    if append_jsonl(&queue_path(&ctx.root), &record).is_err() {
        return None;
    }
    let into_suffix = match record.get("into") {
        Some(Value::String(s)) => format!(" into {s}"),
        _ => String::new(),
    };
    let text = format!("Flushed stub {id}{into_suffix}.");
    Some(emit_success(&ctx.root, "capture flush", parsed.json, &ctx.drift, &record, &text, t0))
}

// The lock module is not used here on purpose: neither lib/capture.mjs writer
// runs under withStoreLock — both are bare appendJsonl calls in Node too.
