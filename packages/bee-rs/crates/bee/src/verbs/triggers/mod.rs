// verbs/triggers — the deferred-decision trigger registry (D2,
// docs/history/knowledge-distill-trigger/plan.md's C2).
//
// A deferred decision ("revisit when upstream lands", "for now, until…")
// used to sink into decisions.jsonl prose with nothing watching it. This
// module gives it a persistent record instead: one JSON file per trigger
// at the CONTROL root (shared across worktrees — a worktree session must
// hit the shared store, never a per-worktree copy, exactly the
// no_route_claim_counts_dir pattern, cells/handlers_write.rs:815-870):
//
//   .bee/triggers/<slug>__<short8>.json
//
// Record shape: `id` (the filename stem), `decision` (short8 of the
// deferring decision), `condition` (prose), `tier` (`predicate` or
// `manual`, derived at `add` time — present `--predicate` makes it
// `predicate`, absent makes it `manual`), `predicate` (optional
// `path-exists:<p>` | `path-missing:<p>` | `path-changed:<p>[,<p>...]`),
// `anchored_at` (path-changed only: the HEAD sha of the tree where `add`
// ran), `status` (`waiting` | `due` | `resolved`),
// `created_at`/`updated_at`, `outcome` (set only by `resolve`).
//
// `path-changed` (finding-recheck-trigger D1) goes true once a commit in
// `<anchored_at>..HEAD` at the CONTROL root touches one of its
// repo-relative paths. The anchor is the HEAD of the tree where `add` ran
// (a feature worktree, usually), so the feature's own commits never fire
// it when that branch merges. A git error or a missing anchor reads as
// true: a watched condition never sinks silently.
//
// Verbs:
//   triggers add     --decision <id> --condition <text> [--predicate <spec>] [--json]
//   triggers list     [--due] [--json]
//   triggers resolve  --id <id> --outcome <text> [--json]
//
// Evaluation happens ON READ (`list`, the `due_and_manual_counts` door
// `bee orient` calls, and the per-prompt `due_count_for_prompt`, which
// re-evaluates only when the control root HEAD moved since its last run —
// cached in `.bee/cache/triggers-last-eval-head`, outside the tracked
// store): a `predicate`-tier trigger still `waiting`
// has its predicate checked, and a true predicate flips it to `due` AND
// PERSISTS that flip — the same write-on-read shape `bee orient`'s own
// `sweep_on_orient` already uses (status_full/orient.rs:260-289).
// `manual`-tier triggers NEVER auto-fire; they only ever surface as
// awaiting confirmation. `resolve` writes `outcome` + `status: resolved`
// into the trigger record ONLY — it never logs a decision itself; the
// capture discipline owns any follow-up decision that outcome implies.
//
// A corrupt or shape-invalid trigger file fails OPEN to a visible
// "unreadable trigger <file> — remedy: delete the file" line, never a
// crash and never a silent skip (fsutil.rs's own Missing/Corrupt split).
//
// Root topology: WORKTREE-NATIVE (`resolve_store_root_worktree`, the same
// door `verbs/reservations` uses) — a worker in a feature worktree must
// be able to run `triggers add`/`list`/`resolve` directly. The verb's OWN
// root (`Ctx.root`, used for timings/drift/emit) stays the worktree's;
// only the trigger STORE itself re-roots onto the control root via
// `rsv::control_root_for`, reservations.mjs's cycle-free git walk
// (`verbs/reservations/leases.rs`), the same one `deferred_queue.rs`'s
// `control_root_string` already reuses for the identical reason.

use super::feedback::{emit_error, emit_success, js_trim, now_iso, parse_shape, ParsedArgs};
use crate::fsutil::{read_json, write_json_atomic, ReadJson};
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_store_root_worktree, RootsWt};
use crate::textutil::truncate_chars_head;
use crate::verbs::reservations as rsv;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

// ─── store paths ────────────────────────────────────────────────────────

fn triggers_dir(control: &Path) -> PathBuf {
    control.join(".bee").join("triggers")
}

fn control_root_path(root: &Path) -> PathBuf {
    let root_s = root.to_string_lossy().into_owned();
    PathBuf::from(rsv::control_root_for(&root_s).unwrap_or(root_s))
}

// ─── record ─────────────────────────────────────────────────────────────

pub(crate) struct TriggerRecord {
    pub(crate) id: String,
    /// The SHORT8 of the deferring decision — the first 8 characters of
    /// its id, never the full id (written at `add`, below). Every join
    /// from a decision onto its triggers goes through this one field.
    pub(crate) decision: String,
    condition: String,
    pub(crate) tier: String,
    predicate: Option<String>,
    /// `path-changed` only: the HEAD sha of the tree where `add` ran.
    anchored_at: Option<String>,
    pub(crate) status: String,
    created_at: String,
    updated_at: String,
    outcome: Option<String>,
}

const KNOWN_TIERS: [&str; 2] = ["predicate", "manual"];
const KNOWN_STATUSES: [&str; 3] = ["waiting", "due", "resolved"];

impl TriggerRecord {
    /// `None` for anything JSON-shaped but missing a required field or
    /// carrying an unknown tier/status — treated exactly like a parse
    /// failure by every caller (fail open to the unreadable-trigger line).
    fn from_value(v: &Value) -> Option<Self> {
        let m = v.as_object()?;
        let id = m.get("id")?.as_str()?.to_string();
        let decision = m.get("decision")?.as_str()?.to_string();
        let condition = m.get("condition")?.as_str()?.to_string();
        let tier = m.get("tier")?.as_str()?.to_string();
        if !KNOWN_TIERS.contains(&tier.as_str()) {
            return None;
        }
        let status = m.get("status")?.as_str()?.to_string();
        if !KNOWN_STATUSES.contains(&status.as_str()) {
            return None;
        }
        let created_at = m.get("created_at").and_then(Value::as_str).unwrap_or("").to_string();
        let updated_at = m.get("updated_at").and_then(Value::as_str).unwrap_or("").to_string();
        let predicate = m.get("predicate").and_then(Value::as_str).map(str::to_string);
        let anchored_at = m.get("anchored_at").and_then(Value::as_str).map(str::to_string);
        let outcome = m.get("outcome").and_then(Value::as_str).map(str::to_string);
        Some(Self { id, decision, condition, tier, predicate, anchored_at, status, created_at, updated_at, outcome })
    }

    fn to_value(&self) -> Value {
        let mut v = json!({
            "id": self.id,
            "decision": self.decision,
            "condition": self.condition,
            "tier": self.tier,
            "predicate": self.predicate,
            "status": self.status,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "outcome": self.outcome,
        });
        if let Some(sha) = &self.anchored_at {
            v["anchored_at"] = json!(sha);
        }
        v
    }
}

// ─── predicate evaluation ───────────────────────────────────────────────

fn is_valid_predicate(spec: &str) -> bool {
    if let Some(list) = spec.strip_prefix("path-changed:") {
        return list.split(',').map(js_trim).all(|p| {
            !p.is_empty() && !Path::new(p).is_absolute() && !p.starts_with('/') && !p.starts_with('\\')
        });
    }
    let after = spec.strip_prefix("path-exists:").or_else(|| spec.strip_prefix("path-missing:"));
    matches!(after, Some(p) if !js_trim(p).is_empty())
}

/// The trimmed HEAD sha of the checkout at `root`, `None` when git cannot
/// name one (no repo, no commit yet).
fn head_sha(root: &Path) -> Option<String> {
    let out = crate::verbs::worktree::run_git(root, &["rev-parse", "HEAD"]);
    let sha = js_trim(out.stdout.as_deref().unwrap_or("")).to_string();
    (out.status == Some(0) && !sha.is_empty()).then_some(sha)
}

/// True when a commit in `<anchor>..HEAD` at `control` touches one of the
/// comma-separated `paths`. A missing anchor or any git failure is ALSO
/// true — a watched condition never reads as waiting because git broke.
fn paths_changed_since(control: &Path, anchor: Option<&str>, paths: &str) -> bool {
    let Some(anchor) = anchor.filter(|a| !a.is_empty()) else { return true };
    let range = format!("{anchor}..HEAD");
    let mut args = vec!["log", "-1", "--format=%H", range.as_str(), "--"];
    args.extend(paths.split(',').map(js_trim).filter(|p| !p.is_empty()));
    let out = crate::verbs::worktree::run_git(control, &args);
    out.status != Some(0) || !js_trim(out.stdout.as_deref().unwrap_or("")).is_empty()
}

/// A relative predicate path resolves against the CONTROL root (where the
/// trigger store itself lives) — the same root a `path-exists`/
/// `path-missing` condition almost always means ("has this file landed in
/// the repo yet"). An absolute path is used as-is. An unrecognized spec
/// (should not happen past `add`'s own validation, but a hand-edited
/// store file could carry one) never fires — fail closed on the
/// PREDICATE, fail open on the READ.
fn predicate_true(control: &Path, spec: &str, anchored_at: Option<&str>) -> bool {
    let resolve = |raw: &str| -> PathBuf {
        let p = Path::new(raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            control.join(p)
        }
    };
    if let Some(p) = spec.strip_prefix("path-exists:") {
        resolve(p).exists()
    } else if let Some(p) = spec.strip_prefix("path-missing:") {
        !resolve(p).exists()
    } else if let Some(paths) = spec.strip_prefix("path-changed:") {
        paths_changed_since(control, anchored_at, paths)
    } else {
        false
    }
}

// ─── slug + filename ────────────────────────────────────────────────────

/// Kebab-slug of `s`, capped at 40 chars: lowercase, runs of
/// non-alphanumeric characters collapse to one `-`, no leading/trailing
/// dash. `"trigger"` when `s` carries no letters or digits at all — a
/// filename stem is never empty.
fn slug_from_text(s: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in s.chars() {
        if out.chars().count() >= 40 {
            break;
        }
        if c.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.extend(c.to_lowercase());
        } else {
            pending_dash = true;
        }
    }
    if out.is_empty() {
        "trigger".to_string()
    } else {
        out
    }
}

/// `<slug>__<short8>.json`, disambiguated with a `-<n>` suffix on the rare
/// collision (two triggers off the same decision with near-identical
/// condition text) so a second `add` never clobbers an existing,
/// different trigger record.
fn trigger_path_new(dir: &Path, slug: &str, short8: &str) -> PathBuf {
    let base = format!("{slug}__{short8}");
    let mut candidate = dir.join(format!("{base}.json"));
    let mut n = 2u32;
    while candidate.exists() {
        candidate = dir.join(format!("{base}-{n}.json"));
        n += 1;
    }
    candidate
}

// ─── read + evaluate-on-read ────────────────────────────────────────────

pub(crate) enum TriggerEntry {
    Ok(Box<TriggerRecord>),
    Unreadable(PathBuf),
}

fn unreadable_line(path: &Path) -> String {
    format!("unreadable trigger {} — remedy: delete the file", path.display())
}

/// The ONE walk of the trigger store, shared by both readers. `evaluate`
/// is the only difference between them: ON, a `predicate`-tier trigger
/// still `waiting` whose predicate is true is flipped to `due` and that
/// flip is PERSISTED (the write-on-read `triggers list` has always
/// performed); OFF, nothing under `.bee/triggers/` is written at all.
///
/// One body, never two copies — a rule checked at two points needs one
/// shared read, or the two points drift and only one of them is right.
///
/// Fail-open throughout, in BOTH modes: a missing directory is simply
/// empty, a file that raced away between listing and reading is skipped,
/// and a corrupt or shape-invalid file becomes `Unreadable` rather than a
/// crash — callers surface that as the delete-remedy line.
fn read_entries(control: &Path, evaluate: bool) -> Vec<TriggerEntry> {
    let dir = triggers_dir(control);
    let mut names: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(entries) => entries
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.ends_with(".json").then_some(name)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let path = dir.join(&name);
        match read_json(&path) {
            ReadJson::Missing => continue,
            ReadJson::Corrupt => out.push(TriggerEntry::Unreadable(path)),
            ReadJson::Parsed(v) => match TriggerRecord::from_value(&v) {
                None => out.push(TriggerEntry::Unreadable(path)),
                Some(mut rec) => {
                    if evaluate && rec.tier == "predicate" && rec.status == "waiting"
                        && let Some(spec) = rec.predicate.clone()
                            && predicate_true(control, &spec, rec.anchored_at.as_deref()) {
                                rec.status = "due".to_string();
                                rec.updated_at = now_iso();
                                let _ = write_json_atomic(&path, &rec.to_value());
                            }
                    out.push(TriggerEntry::Ok(Box::new(rec)));
                }
            },
        }
    }
    out
}

/// The evaluating reader — `triggers list` and `bee orient`'s counts. The
/// predicate flip is ON, so this call can WRITE the store it reads.
fn read_and_evaluate(control: &Path) -> Vec<TriggerEntry> {
    read_entries(control, true)
}

/// The read-only reader: the same walk with the predicate flip OFF, so it
/// promises ZERO mutation — every file under `.bee/triggers/` is
/// byte-identical after the call, including a `predicate`-tier trigger
/// still `waiting` whose predicate is true. A refusal path that writes is
/// not a refusal path, so the derived contract-status read
/// (`verbs/decisions/read.rs`, slp-contract D1/D2) reaches the trigger
/// store through here and NEVER through `read_and_evaluate`.
///
/// `root` is the caller's OWN root (a decisions-store root, possibly a
/// worktree); this re-roots onto the control root itself, exactly the way
/// `trigger_registered` and every other trigger-store access in this
/// module does.
pub(crate) fn read_without_evaluating(root: &Path) -> Vec<TriggerEntry> {
    read_entries(&control_root_path(root), false)
}

/// `bee orient`'s door (status_full/orient.rs): `(due, awaiting
/// confirmation)` — `due` counts `predicate`-tier triggers whose flip has
/// landed, `awaiting confirmation` counts `manual`-tier triggers still
/// `waiting` (a manual trigger never reaches `due`; it only ever waits
/// for a human, then gets `resolve`d). Read-only from the caller's
/// perspective; the predicate flip this performs is the same
/// write-on-read `triggers list` performs.
/// D2's write-path law (`decisions log`'s `--trigger` flag,
/// knowledge-distill-trigger's kdt-3): true when `id` names a shape-valid
/// trigger record file under `control`'s `.bee/triggers/` — the same
/// fail-open shape check `read_and_evaluate` applies, so a corrupt or
/// malformed file never counts as "registered" (it only ever surfaces
/// separately, via `triggers list`'s unreadable line). `root` is the
/// caller's OWN root (a decisions-store root, possibly a worktree); this
/// re-roots onto the control root itself, the same way every other
/// trigger-store access in this module does.
pub(crate) fn trigger_registered(root: &Path, id: &str) -> bool {
    if !is_plain_id(id) {
        return false;
    }
    let control = control_root_path(root);
    let path = triggers_dir(&control).join(format!("{id}.json"));
    match read_json(&path) {
        ReadJson::Parsed(v) => TriggerRecord::from_value(&v).is_some(),
        _ => false,
    }
}

/// The per-prompt door (finding-recheck-trigger D2): the count of
/// `predicate`-tier triggers at `due`. Evaluation (and so any `git log`)
/// runs only when the control root HEAD differs from the sha cached in
/// `.bee/cache/triggers-last-eval-head`; an unchanged HEAD counts the stored
/// statuses as they are. An unreadable HEAD always evaluates and caches
/// nothing. No trigger store at all is zero, with nothing written.
pub(crate) fn due_count_for_prompt(control: &Path) -> usize {
    let dir = triggers_dir(control);
    if !dir.is_dir() {
        return 0;
    }
    let cache = eval_head_cache(control);
    let head = head_sha(control);
    let cached = std::fs::read_to_string(&cache).ok();
    let entries = match &head {
        Some(sha) if cached.as_deref().map(js_trim) == Some(sha.as_str()) => read_entries(control, false),
        _ => {
            let entries = read_and_evaluate(control);
            if let Some(sha) = &head {
                if let Some(parent) = cache.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&cache, sha);
            }
            entries
        }
    };
    entries
        .iter()
        .filter(|e| matches!(e, TriggerEntry::Ok(r) if r.tier == "predicate" && r.status == "due"))
        .count()
}

/// The prompt door's HEAD cache. It lives in `.bee/cache/`, which every
/// onboarded repo git-ignores, never in the tracked `.bee/triggers/` store:
/// a HEAD sha that changes on every commit must not show as a repo change.
fn eval_head_cache(control: &Path) -> PathBuf {
    control.join(".bee").join("cache").join("triggers-last-eval-head")
}

pub(crate) fn due_and_manual_counts(control: &Path) -> (usize, usize) {
    let mut due = 0usize;
    let mut manual_waiting = 0usize;
    for entry in read_and_evaluate(control) {
        if let TriggerEntry::Ok(rec) = entry {
            if rec.tier == "predicate" && rec.status == "due" {
                due += 1;
            } else if rec.tier == "manual" && rec.status == "waiting" {
                manual_waiting += 1;
            }
        }
    }
    (due, manual_waiting)
}

// ─── argv plumbing ──────────────────────────────────────────────────────

struct Ctx {
    root: PathBuf,
    control: PathBuf,
    drift: crate::registry::Drift,
}

fn preamble(cmd: &str, pre_json: bool, t0: Instant) -> Result<Option<Ctx>, ExitCode> {
    let Ok(cwd) = std::env::current_dir() else { return Ok(None) };
    let root = match resolve_store_root_worktree(&cwd) {
        RootsWt::Go(r) => r.root,
        RootsWt::Unsupported(why) => return Err(emit_unsupported_root(&cwd, cmd, pre_json, t0, &why)),
        RootsWt::None => return Err(emit_no_root_error(&cwd, cmd, pre_json, t0)),
    };
    let control = control_root_path(&root);
    let drift = check_manifest_drift(&root);
    Ok(Some(Ctx { root, control, drift }))
}

fn flag<'a>(parsed: &'a ParsedArgs, name: &str) -> Option<&'a str> {
    parsed.flags.get(name).map(|s| js_trim(s)).filter(|s| !s.is_empty())
}

struct ListFlags {
    due: bool,
    json: bool,
}

/// `triggers list`'s own tiny parser: `parse_shape` (feedback.rs) only
/// ever produces a bare boolean for `--json`, and `--due` needs the same
/// shape. Any other token refuses the whole parse (`None`), which — same
/// as every `parse_shape(...)?` call site in this crate — falls through
/// `try_native` to the top-level "unsupported command shape" emission.
fn parse_list_flags(rest: &[OsString]) -> Option<ListFlags> {
    let mut due = false;
    let mut json = false;
    for tok in rest {
        match tok.to_str()? {
            "--due" => due = true,
            "--json" => json = true,
            _ => return None,
        }
    }
    Some(ListFlags { due, json })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "triggers" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let rest = &args[2..];
    match verb {
        "add" => run_add(parse_shape(rest, &["decision", "condition", "predicate"])?, t0),
        "list" => run_list(rest, t0),
        "resolve" => run_resolve(parse_shape(rest, &["id", "outcome"])?, t0),
        _ => None,
    }
}

// ─── add ─────────────────────────────────────────────────────────────────

/// Validate, anchor, and write one trigger record; `Err` is the refusal
/// line and means nothing was written. A `path-changed` predicate anchors
/// on the HEAD of `root` — the tree where `add` runs, NOT the control
/// root — so the reviewed branch's own commits never fire it after merge.
fn add_record(
    root: &Path,
    control: &Path,
    decision: &str,
    condition: &str,
    predicate: Option<&str>,
) -> Result<TriggerRecord, String> {
    let cmd = "triggers add";
    let Some(decision_id) = known_decision_id(control, decision) else {
        return Err(format!(
            "bee {cmd}: --decision {decision} names no decision in the store. FIX: pass the \
             decision's store event id (8+ characters), not a CONTEXT D-label; find it with bee \
             decisions search --text <words>."
        ));
    };
    if let Some(p) = predicate
        && !is_valid_predicate(p) {
            return Err(format!(
                "bee {cmd}: --predicate must be path-exists:<path>, path-missing:<path>, or \
                 path-changed:<path>[,<path>...] with repo-relative paths (a path containing a \
                 comma cannot be watched), got {p:?}."
            ));
        }
    let anchored_at = match predicate {
        Some(p) if p.starts_with("path-changed:") => match head_sha(root) {
            Some(sha) => Some(sha),
            None => {
                return Err(format!(
                    "bee {cmd}: --predicate path-changed needs a git HEAD at {} to anchor on.",
                    root.display()
                ))
            }
        },
        _ => None,
    };
    let tier = if predicate.is_some() { "predicate" } else { "manual" };
    let short8 = truncate_chars_head(&decision_id, 8);
    let dir = triggers_dir(control);
    let path = trigger_path_new(&dir, &slug_from_text(condition), &short8);
    let id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| "trigger".to_string());
    let ts = now_iso();
    let rec = TriggerRecord {
        id,
        decision: short8,
        condition: condition.to_string(),
        tier: tier.to_string(),
        predicate: predicate.map(str::to_string),
        anchored_at,
        status: "waiting".to_string(),
        created_at: ts.clone(),
        updated_at: ts,
        outcome: None,
    };
    if write_json_atomic(&path, &rec.to_value()).is_err() {
        return Err(format!("bee {cmd}: could not write trigger record."));
    }
    // The next prompt must evaluate the new trigger even if HEAD is still.
    let _ = std::fs::remove_file(eval_head_cache(control));
    Ok(rec)
}

fn known_decision_id(control: &Path, raw: &str) -> Option<String> {
    let ids: Vec<String> = crate::verbs::decisions::decision_target_candidates(control)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    crate::verbs::decisions::resolve_store_citation(&ids, raw)
}

fn run_add(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "triggers add";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let Some(decision) = flag(&parsed, "decision") else {
        return Some(emit_error(&ctx.root, cmd, parsed.json, &format!("bee {cmd}: --decision is required."), t0));
    };
    let Some(condition) = flag(&parsed, "condition") else {
        return Some(emit_error(&ctx.root, cmd, parsed.json, &format!("bee {cmd}: --condition is required."), t0));
    };
    let rec = match add_record(&ctx.root, &ctx.control, decision, condition, flag(&parsed, "predicate")) {
        Ok(rec) => rec,
        Err(msg) => return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0)),
    };
    let text = format!("Registered {} trigger {} for decision {}.", rec.tier, rec.id, rec.decision);
    Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &rec.to_value(), &text, t0))
}

// ─── list ────────────────────────────────────────────────────────────────

fn run_list(rest: &[OsString], t0: Instant) -> Option<ExitCode> {
    let cmd = "triggers list";
    let ListFlags { due, json } = parse_list_flags(rest)?;
    let ctx = match preamble(cmd, json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let entries = read_and_evaluate(&ctx.control);
    let mut lines: Vec<String> = Vec::new();
    let mut trigger_values: Vec<Value> = Vec::new();
    let mut unreadable_values: Vec<Value> = Vec::new();
    for entry in entries {
        match entry {
            TriggerEntry::Unreadable(path) => {
                lines.push(unreadable_line(&path));
                unreadable_values.push(json!(path.display().to_string()));
            }
            TriggerEntry::Ok(rec) => {
                let surfaced = rec.status == "due" || (rec.tier == "manual" && rec.status == "waiting");
                if due && !surfaced {
                    continue;
                }
                lines.push(format!("- {} [{}/{}] {}", rec.id, rec.tier, rec.status, rec.condition));
                trigger_values.push(rec.to_value());
            }
        }
    }
    let text = if lines.is_empty() { "No triggers.".to_string() } else { lines.join("\n") };
    let result = json!({ "triggers": trigger_values, "unreadable": unreadable_values });
    Some(emit_success(&ctx.root, cmd, json, &ctx.drift, &result, &text, t0))
}

// ─── resolve ─────────────────────────────────────────────────────────────

fn is_plain_id(s: &str) -> bool {
    !s.is_empty() && !s.contains('/') && !s.contains('\\') && !s.contains("..")
}

fn run_resolve(parsed: ParsedArgs, t0: Instant) -> Option<ExitCode> {
    let cmd = "triggers resolve";
    let ctx = match preamble(cmd, parsed.pre_json, t0) {
        Err(code) => return Some(code),
        Ok(c) => c?,
    };
    let Some(id) = flag(&parsed, "id") else {
        return Some(emit_error(&ctx.root, cmd, parsed.json, &format!("bee {cmd}: --id is required."), t0));
    };
    let Some(outcome) = flag(&parsed, "outcome") else {
        return Some(emit_error(&ctx.root, cmd, parsed.json, &format!("bee {cmd}: --outcome is required."), t0));
    };
    if !is_plain_id(id) {
        let msg = format!("bee {cmd}: trigger id must be a plain id (no path separators).");
        return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
    }
    let path = triggers_dir(&ctx.control).join(format!("{id}.json"));
    match read_json(&path) {
        ReadJson::Missing => {
            let msg = format!("bee {cmd}: no trigger with id \"{id}\".");
            Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0))
        }
        ReadJson::Corrupt => Some(emit_error(&ctx.root, cmd, parsed.json, &unreadable_line(&path), t0)),
        ReadJson::Parsed(v) => {
            let Some(mut rec) = TriggerRecord::from_value(&v) else {
                return Some(emit_error(&ctx.root, cmd, parsed.json, &unreadable_line(&path), t0));
            };
            rec.status = "resolved".to_string();
            rec.outcome = Some(outcome.to_string());
            rec.updated_at = now_iso();
            if write_json_atomic(&path, &rec.to_value()).is_err() {
                let msg = format!("bee {cmd}: could not write trigger record.");
                return Some(emit_error(&ctx.root, cmd, parsed.json, &msg, t0));
            }
            let text = format!("Resolved trigger {id}: {outcome}");
            Some(emit_success(&ctx.root, cmd, parsed.json, &ctx.drift, &rec.to_value(), &text, t0))
        }
    }
}

// ─── tests ──────────────────────────────────────────────────────────────
