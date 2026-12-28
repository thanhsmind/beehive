// the capture, decision and bypass nudges
//
// Split out of the single 2.8k-line hooks/session_close.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::fsutil::{read_json, ReadJson};
use crate::hooks::adapter::{emit_hook_output, encode_block, log_crash, now_iso, read_hook_context, HookContext};
use crate::hooks::Outcome;
use crate::jsjson::{self, js_to_string};
use crate::state::{bypass_level, capture_queue_threshold, read_config_raw};
use crate::verbs::state_group::{execution_by_auto, scope_pending, scope_pending_text};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// ─── maybeCaptureQueueNudge (decision 0017) ────────────────────────────────

/// Pending (stub-minus-flush) capture-queue rows, in file order — the same
/// membership `pending_capture_stub_ids` used to compute on its own; kept
/// here as the single read so U3's threshold check (count + oldest `at`)
/// and the nudge's dedup hash (ids only) share one pass over the file.
pub(crate) fn pending_capture_stubs(root: &Path) -> Vec<Value> {
    let events = read_jsonl(&root.join(".bee").join("capture-queue.jsonl"));
    let mut flushed: HashSet<String> = HashSet::new();
    let mut stubs: Vec<Value> = Vec::new();
    for event in &events {
        if !event.is_object() {
            continue;
        }
        let kind = event.get("kind").and_then(Value::as_str);
        let id_truthy = event.get("id").map(js_truthy).unwrap_or(false);
        if kind == Some("flush") && id_truthy {
            if let Some(k) = event.get("id").and_then(primitive_key) {
                flushed.insert(k);
            }
        } else if kind == Some("stub") && id_truthy {
            stubs.push(event.clone());
        }
    }
    stubs
        .into_iter()
        .filter(|s| {
            s.get("id").and_then(primitive_key).map(|k| !flushed.contains(&k)).unwrap_or(true)
        })
        .collect()
}

/// A queued stub that is a SETTLEMENT — something a session decided and owes
/// a spec merge for — as opposed to bookkeeping the queue also carries.
///
/// Two other kinds ride the same queue and must not escalate the nudge:
/// `touches-sweep` rows (one per citation a decision change touched) and
/// `promote` rows (a pointer at a feature's promote proposal). Neither is a
/// settlement, and neither is actionable by the session that reads the
/// message — a sweep row typically belongs to another feature entirely.
///
/// Measured 2026-08-26 on this repo: 20 sweep + 8 promote + 6 settlements.
/// Thresholding on all 34 meant the blocker said "flush before new work"
/// about work the reader could not do, every session, which is how a signal
/// stops being read (pattern-20260825-a-guard-that-cannot-pass-teaches-agents
/// -to-ack-it). Nothing is dropped from the queue here: every kind is still
/// tracked, listed and flushable — only the ESCALATION narrows.
pub(crate) fn is_settlement_stub(stub: &Value) -> bool {
    !matches!(stub.get("source").and_then(Value::as_str), Some("touches-sweep") | Some("promote"))
}

/// The oldest pending stub's `at`, in epoch ms — NaN when there is no
/// pending stub or its `at` doesn't parse (an unresolvable timestamp is
/// never treated as a breach, same fallback shape the rest of this hook
/// uses for unparseable dates).
pub(crate) fn oldest_pending_stub_at_ms(stubs: &[Value]) -> f64 {
    stubs
        .iter()
        .filter_map(|s| js_date_parse_value(s.get("at").unwrap_or(&Value::Null)))
        .fold(f64::NAN, |acc, ms| if acc.is_nan() || ms < acc { ms } else { acc })
}

pub(crate) fn maybe_capture_queue_nudge(
    root: &Path,
) -> Result<Option<String>, Flow> {
    let stubs = pending_capture_stubs(root);
    if stubs.is_empty() {
        return Ok(None);
    }
    let mut ids: Vec<String> =
        stubs.iter().map(|s| js_to_string(s.get("id").unwrap_or(&Value::Null))).collect();
    ids.sort(); // JS default sort over string ids
    let hash = ids.join("|");
    if !should_inject(root, "capture-queue-nudge", &hash)? {
        return Ok(None);
    }
    mark_injected(root, "capture-queue-nudge", &hash)?;
    let count = stubs.len();
    // Escalation reads SETTLEMENTS only. Sweep and promote rows stay queued,
    // listed and flushable — they simply do not push the nudge into overdue
    // wording that tells the reader to flush settlements before new work.
    let settlements: Vec<Value> = stubs.iter().filter(|s| is_settlement_stub(s)).cloned().collect();
    let settlement_count = settlements.len();
    let other_count = count - settlement_count;
    // U3: past the configured threshold — count exceeds it, OR the oldest
    // pending stub is older than the configured day count — the nudge
    // escalates to overdue wording naming the breach. Never a hard block:
    // this is still an advisory Stop message, same as the wording below.
    let config = read_config_raw(root);
    let threshold = capture_queue_threshold(&config);
    let oldest_ms = oldest_pending_stub_at_ms(&settlements);
    let oldest_age_days = if oldest_ms.is_nan() { None } else { Some((now_ms() - oldest_ms) / 86_400_000.0) };
    let over_count = settlement_count as u64 > threshold.count;
    let over_age = oldest_age_days.map(|d| d > threshold.days).unwrap_or(false);
    let also = if other_count > 0 {
        format!(" ({other_count} sweep/promote row(s) also queued — tracked, not settlements)")
    } else {
        String::new()
    };
    if over_count || over_age {
        let oldest_days = oldest_age_days.unwrap_or(0.0).max(0.0).floor() as u64;
        return Ok(Some(format!(
            "bee capture queue (decision 0017): OVERDUE — {settlement_count} settlement stub(s) \
pending, oldest {oldest_days} days — flush before new work.{also} Flush them now via \
bee-capturing (drain oldest-first, merge each into its area spec) — or they must survive \
into the next session's preamble, never be dropped."
        )));
    }
    if settlement_count == 0 {
        return Ok(Some(format!(
            "bee capture queue (decision 0017): no settlement stub is waiting.{also}"
        )));
    }
    Ok(Some(format!(
        "bee capture queue (decision 0017): {settlement_count} settlement stub(s) are queued and \
unflushed.{also} Flush them now via bee-capturing (drain oldest-first, merge each into its \
area spec) — or they must survive into the next session's preamble, never be dropped."
    )))
}

// ─── maybeCaptureNudge (decision 0003) ─────────────────────────────────────

/// state.mjs resolveProductRoot — warnings replicated byte-for-byte; emitted
/// on EVERY call, exactly as the .mjs re-runs it per call site.
pub(crate) fn resolve_product_root(root: &Path, config: &Map<String, Value>, stderr: &mut String) -> PathBuf {
    let configured = match config.get("product_root") {
        None | Some(Value::Null) => return root.to_path_buf(),
        Some(Value::String(s)) if s.is_empty() => return root.to_path_buf(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => {
            let type_of = match other {
                Value::Bool(_) => "boolean",
                Value::Number(_) => "number",
                _ => "object",
            };
            stderr.push_str(&format!(
                "bee: .bee/config.json product_root must be a string path (got {type_of}); \
ignoring it and using the bee root.\n"
            ));
            return root.to_path_buf();
        }
    };
    let candidate = Path::new(&configured);
    let resolved: PathBuf = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        normalize_join(root, candidate)
    };
    let is_dir = std::fs::metadata(&resolved).map(|m| m.is_dir()).unwrap_or(false);
    if !is_dir {
        stderr.push_str(&format!(
            "bee: config product_root \"{configured}\" -> \"{}\" is not an existing directory; \
product-doc reads (docs/backlog.md, docs/specs/) will find nothing until you fix \
.bee/config.json product_root. (GitHub #14)\n",
            resolved.display()
        ));
    }
    resolved
}

/// path.resolve(root, rel) for ordinary relative paths ('.'/'..' collapsed).
pub(crate) fn normalize_join(root: &Path, rel: &Path) -> PathBuf {
    let mut out = root.to_path_buf();
    for comp in rel.components() {
        use std::path::Component;
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The newest .md mtimeMs under dir (flat or recursive). Err = fs error the
/// .mjs would throw (caught by the nudge's own try → null).
pub(crate) fn newest_md(dir: &Path, recursive: bool) -> Result<f64, ()> {
    let mut newest = 0.0f64;
    if !dir.exists() {
        return Ok(newest);
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let entries = std::fs::read_dir(&current).map_err(|_| ())?;
        for entry in entries {
            let entry = entry.map_err(|_| ())?;
            let ft = entry.file_type().map_err(|_| ())?;
            if ft.is_dir() {
                if recursive {
                    stack.push(entry.path());
                }
                continue;
            }
            if !ft.is_file() || !entry.file_name().to_string_lossy().ends_with(".md") {
                continue;
            }
            let meta = std::fs::metadata(entry.path()).map_err(|_| ())?;
            let mtime = meta
                .modified()
                .map_err(|_| ())?
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            if mtime > newest {
                newest = mtime;
            }
        }
    }
    Ok(newest)
}

pub(crate) fn maybe_capture_nudge(
    root: &Path,
    config: &Map<String, Value>,
    stderr: &mut String,
) -> Result<Option<String>, Flow> {
    // state.mjs is import-gated by the wrapper already; resolveProductRoot may
    // warn (replicated), then the docs trees are checked.
    let product_root = resolve_product_root(root, config, stderr);
    let specs_dir = product_root.join("docs").join("specs");
    let knowledge_dir = product_root.join("docs").join("knowledge");
    if !specs_dir.exists() && !knowledge_dir.exists() {
        return Ok(None);
    }
    let Some((id, date)) = newest_active_decision(root) else { return Ok(None) };
    let decision_ts = if js_truthy(&date) { js_date_parse_value(&date) } else { None };
    let Some(decision_ts) = decision_ts.filter(|t| *t != 0.0) else {
        return Ok(None); // !decisionTs (0 or NaN)
    };
    let Ok(newest_spec) = newest_md(&specs_dir, false).and_then(|a| Ok(a.max(newest_md(&knowledge_dir, true)?)))
    else {
        return Ok(None); // fs throw → catch → null
    };
    if decision_ts <= newest_spec {
        return Ok(None);
    }
    let hash_src = if js_truthy(&id) { id } else { date };
    let hash = js_to_string(&hash_src);
    if !should_inject(root, "capture-nudge", &hash)? {
        return Ok(None);
    }
    mark_injected(root, "capture-nudge", &hash)?;
    // knowledge.mjs is imported AFTER the mark in the .mjs — a missing module
    // throws there and the nudge is consumed without being emitted.
    if bundle_mode(root, config, stderr) {
        return Ok(Some(
            "bee capture nudge (decision 0003): the newest decision is more recent than every \
concept in the knowledge bundle (docs/knowledge/) — a settled outcome may exist only \
in the decision log and the chat. Before finishing, invoke bee-capturing capture to \
author it as a concept in the touched area's bundle folder (or confirm no area is affected)."
                .to_string(),
        ));
    }
    Ok(Some(
        "bee capture nudge (decision 0003): the newest decision is more recent than every \
area spec under docs/specs/ — a settled outcome may exist only in the decision log \
and the chat. Before finishing, invoke bee-capturing capture to merge it into the \
touched area's spec (or confirm no spec is affected)."
            .to_string(),
    ))
}

// ─── maybeDecisionNudge (repository-harness lesson) ────────────────────────

pub(crate) fn git_status_porcelain(root: &Path) -> Result<String, ()> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let mut out = child.stdout.take().ok_or(())?;
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = Vec::new();
        let _ = out.read_to_end(&mut buf);
        buf
    });
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if start.elapsed().as_millis() > 3000 {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(()); // execSync timeout → throw → catch → null
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(_) => return Err(()),
        }
    };
    let buf = reader.join().map_err(|_| ())?;
    if !status.success() {
        return Err(()); // execSync non-zero exit → throw
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub(crate) fn nudge_allowed(path: &str) -> bool {
    // /^(\.bee\/|docs\/|plans\/|AGENTS\.md$)/
    path.starts_with(".bee/") || path.starts_with("docs/") || path.starts_with("plans/") || path == "AGENTS.md"
}

pub(crate) fn maybe_decision_nudge(root: &Path) -> Result<Option<String>, Flow> {
    let Ok(out) = git_status_porcelain(root) else { return Ok(None) };
    let mut changed: Vec<String> = out
        .split('\n')
        .map(|line| {
            // line.slice(3).trim().replace(/^"|"$/g, "")
            let sliced: String = line.chars().skip(3).collect();
            let mut s = sliced.trim();
            if let Some(x) = s.strip_prefix('"') {
                s = x;
            }
            if let Some(x) = s.strip_suffix('"') {
                s = x;
            }
            s.to_string()
        })
        .filter(|p| !p.is_empty())
        .filter(|p| !nudge_allowed(p))
        .collect();
    if changed.is_empty() {
        return Ok(None);
    }
    let last_ts = newest_active_decision(root)
        .and_then(|(_, date)| if js_truthy(&date) { js_date_parse_value(&date) } else { Some(0.0) })
        .unwrap_or(0.0);
    if last_ts != 0.0 && !last_ts.is_nan() && now_ms() - last_ts < DECISION_RECENT_MS {
        return Ok(None);
    }
    let count = changed.len();
    changed.sort();
    let hash = changed.join("|");
    if !should_inject(root, "decision-nudge", &hash)? {
        return Ok(None);
    }
    mark_injected(root, "decision-nudge", &hash)?;
    Ok(Some(format!(
        "bee decision review: {count} source file(s) changed with no bee flow active \
and no recent decision logged. Before finishing, ask the user: is there a durable \
decision or convention here worth recording? If yes: bee decisions log \
--decision \"...\" --rationale \"...\" --relation none (or supersedes:<id>/touches:<id> \
if it changes an earlier one) (or a dated learning in docs/history/learnings/). \
If not, carry on."
    )))
}

// ─── maybeBypassBlock (GitHub #18) ─────────────────────────────────────────

fn session_record(root: &Path, session_id: Option<&str>) -> Map<String, Value> {
    let control = control_root_for_root(root);
    let bound = session_id
        .and_then(|sid| read_session_record(root, sid))
        .and_then(|s| s.get("lane").and_then(Value::as_str).map(str::trim).filter(|l| is_plain_id(l)).map(str::to_string));
    if let Some(lane) = bound
        && let ReadJson::Parsed(Value::Object(record)) =
            read_json_failopen(&control.join(".bee").join("lanes").join(format!("{lane}.json")))
        && record.get("feature").and_then(Value::as_str) == Some(lane.as_str())
    {
        return record;
    }
    match read_json_failopen(&root.join(".bee").join("state.json")) {
        ReadJson::Parsed(Value::Object(state)) => state,
        _ => Map::new(),
    }
}

pub(crate) fn maybe_bypass_block(
    root: &Path,
    ctx: &HookContext,
    config: &Map<String, Value>,
    session_id: Option<&str>,
    stderr: &mut String,
) -> Result<Option<String>, Flow> {
    if ctx.event != "Stop" {
        return Ok(None);
    }
    let level = bypass_level(config);
    let pipeline = resolve_pipeline(root, ctx, session_id, stderr)?;
    let record = match pipeline {
        Pipeline::Ok { record } => *record,
        Pipeline::Refused => read_state_record(root)?,
    };
    let phase_val = if js_truthy(&record.phase) { record.phase.clone() } else { Value::String("idle".into()) };
    // PHASE_GATE property lookup coerces the key to a string.
    let phase = js_to_string(&phase_val);
    if phase == "idle" || phase == "compounding-complete" {
        return Ok(None);
    }
    let gate = "execution";
    // Gate 2 is the MERGED shape+execution approval, so it has passed only
    // when BOTH components are true. Testing `execution` alone would let a
    // half-open merged gate slip past the very net that exists to close it:
    // the standalone `--name` path can still grant one component without the
    // other, and a record in that state is not an approved Gate 2.
    let merged_passed = ["shape", gate]
        .iter()
        .all(|field| record.gates.get(*field) == Some(&Value::Bool(true)));
    let target = session_record(root, session_id);
    let store = control_root_for_root(root);
    let pending = scope_pending(&store, &target);
    if merged_passed {
        let promoted = matches!(pending, Ok(true)) && matches!(execution_by_auto(&store, &target), Ok(true));
        let key = "scope-stop-net";
        let hash = format!("{}:{phase}", session_id.unwrap_or("nosession"));
        if !promoted || !should_inject(root, key, &hash)? {
            return Ok(None);
        }
        mark_injected(root, key, &hash)?;
        let lane = target.get("feature").and_then(Value::as_str);
        let lane = lane.filter(|f| store.join(".bee").join("lanes").join(format!("{f}.json")).exists());
        return Ok(Some(scope_pending_text(&target, lane)));
    }
    if level == "off" || phase != "planning" || !matches!(pending, Ok(false)) {
        return Ok(None);
    }
    let key = "bypass-stop-net";
    let hash = format!("{}:{phase}:{gate}:{level}", session_id.unwrap_or("nosession"));
    if !should_inject(root, key, &hash)? {
        return Ok(None);
    }
    mark_injected(root, key, &hash)?;

    // Planning's gate is the merged shape+execution approval, numbered 2 since
    // validation-diet D2 folded the old standalone execution gate (then Gate 3)
    // into it. The gate field is never "shape" here — PHASE_GATE maps
    // planning→execution — so the label names the component being set.
    let gate_no = "2";
    let consult_sentence = if record.mode == Value::String("high-risk".into()) {
        // `bee state advisor-ref record` used to be prescribed here. It is
        // declared in the registry and NOT built into this binary (the R6
        // Node deletion took its only implementation), so this hook was
        // handing the agent a command that answers with a refusal — at the
        // one moment the agent is being told not to ask the human. It names
        // the working record instead; the registry marker on
        // `state.advisor-ref.record` carries the same fix.
        "High-risk execution requires a live advisor consult first: resolve the advisor from \
config (team.<runtime>.advisor), run it read-only with the evidence bundle on stdin, then \
record it with bee decisions log --decision \"advisor consult: <identity>\" \
--rationale \"<the digest, or the path holding it>\" --relation none — do this BEFORE \
setting the gate. "
    } else {
        ""
    };
    Ok(Some(format!(
        "⚡ GATE BYPASS ({level}): you are stopping mid-{phase} with Gate {gate_no} \
(shape+execution) still pending, and nothing here waits for the owner: the scope is answered or \
not owed — do NOT ask the human. {consult_sentence}Set the gate yourself now: \
bee gate --merge --approved true --actor auto --reason \"<why>\" (it \
writes the audit row itself); post the short \"⚡ auto-approved \
Gate {gate_no} (bypass)\" line; then CONTINUE to the next phase. Do not re-emit the \
gate question. (If you genuinely need information only the human holds — not a \
rubber-stamp — ask that specific question instead; this net blocks once, then steps \
aside.)"
    )))
}

// ─── tests: U3 capture-queue pressure escalation ───────────────────────────
