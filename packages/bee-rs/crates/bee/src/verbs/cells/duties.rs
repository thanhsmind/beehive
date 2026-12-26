use super::{default_gate_approved, evidence_bases, lane_record_gates, live_proof_path, log_decision, proof_path_is_url, LIVE_PROOF_FIX};
use crate::verbs::test_impact::is_code_path;
use crate::verbs::verify::{apply_for_cell, conclusion_of, decided_for, draft_for, few_checks_now, owed, plan_for, plan_written, restore, self_approved, Action, GapKind, Item, MapState, Request, Saved, Stage, NO_CHECK, PROVE_EACH, SCHEMA, STARTED};
use crate::verbs::worktree::{commit_unsigned, run_git, run_git_stdin};
use serde_json::{json, Map, Value};
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

const RECORD: &str = "record.json";
const RECORD_LIMIT: u64 = 8 * 1024 * 1024;
const PASSING: [&str; 2] = ["local_pass", "verified"];

fn record_at(path: &Path) -> Option<Value> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > RECORD_LIMIT {
        return None;
    }
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    (value.get("schema").and_then(Value::as_str) == Some(SCHEMA)).then_some(value)
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn newest_quick(store: &Path, code: &[&str], since: Option<SystemTime>) -> Value {
    let runs = std::fs::read_dir(store.join(".bee").join("verdict-runs")).into_iter().flatten().flatten();
    runs.filter_map(|run| {
        let path = run.path().join(RECORD);
        let at = modified(&path)?;
        if since.is_some_and(|since| at < since) {
            return None;
        }
        let record = record_at(&path)?;
        if record.get("stage").and_then(Value::as_str) != Some("quick") {
            return None;
        }
        let files = record.get("files").and_then(Value::as_array)?;
        if !code.iter().all(|file| files.iter().any(|f| f.as_str() == Some(file))) {
            return None;
        }
        Some((at, json!({"run_id": record.get("run_id"), "conclusion": conclusion_of(&record)})))
    })
    .max_by_key(|(at, _)| *at)
    .map_or(Value::Null, |(_, quick)| quick)
}

pub(crate) fn cap_verify(store: &Path, tree: &Path, cell: &Map<String, Value>, files_changed: &[Value], map_written: bool) -> Option<Value> {
    let mut verify = code_verify(store, tree, cell, files_changed, map_written);
    let feature = cell.get("feature").and_then(Value::as_str).unwrap_or_default();
    if let Some(verify) = &mut verify {
        let few = few_checks_now(tree, feature);
        if !few.is_empty() {
            verify["few_checks"] = json!(few);
        }
    }
    if cell.get("role").and_then(Value::as_str) == Some("test") {
        let cells = crate::verbs::cells::list_cells(store, Some(feature), None).unwrap_or_default();
        let behaviors: Vec<Value> = owed(tree, feature, &cells).into_iter().map(|(behavior, lacks)| json!({"behavior": behavior, "lacks": lacks})).collect();
        if !behaviors.is_empty() {
            verify.get_or_insert_with(|| json!({"acceptance": "unverified", "duties": [], "quick": null}))["behaviors"] = Value::Array(behaviors);
        }
    }
    verify
}

fn code_verify(store: &Path, tree: &Path, cell: &Map<String, Value>, files_changed: &[Value], map_written: bool) -> Option<Value> {
    let plan_of = if map_written { plan_written } else { plan_for };
    let files = changed_paths(files_changed);
    let code: Vec<&str> = files.iter().map(String::as_str).filter(|f| is_code_path(f)).collect();
    if code.is_empty() {
        return None;
    }
    let claimed = cell
        .get("trace")
        .and_then(|t| t.get("claimed_at"))
        .and_then(Value::as_str)
        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
        .map(SystemTime::from);
    let edited = code.iter().filter_map(|f| modified(&tree.join(f))).max();
    let quick = newest_quick(store, &code, claimed.max(edited));
    let request = Request { stage: Stage::Affected, base: None, files: Some(files.clone()) };
    let mut unchecked: Vec<String> = Vec::new();
    let (duties, gap) = match plan_of(tree, &request) {
        Ok(report) if matches!(report.map.state, MapState::Missing) => {
            let named = report.map.gaps.iter().find(|g| g.kind != GapKind::NoData).or_else(|| report.map.gaps.first());
            let gap = named.map_or_else(
                || GapKind::MapMissing.word().to_string(),
                |g| format!("{}: {}", g.kind.word(), g.detail),
            );
            (Vec::new(), Some(gap))
        }
        Ok(report) => {
            let quickly = Request { stage: Stage::Quick, base: None, files: Some(files.clone()) };
            let deferred = plan_of(tree, &quickly).map(|plan| plan.deferred).unwrap_or_default();
            let reason = |duty: &Item| {
                let same = deferred.iter().find(|d| d.feature == duty.feature && d.behavior == duty.behavior && d.check == duty.check);
                same.and_then(|d| d.state.words().1).unwrap_or("not_run")
            };
            let duties = report
                .planned
                .iter()
                .map(|item| json!({"feature": item.feature, "behavior": item.behavior, "check": item.check, "reason": reason(item)}))
                .collect();
            if map_written {
                let bare = report.map.gaps.iter().filter(|g| g.kind == GapKind::NoCheck && g.detail.starts_with(NO_CHECK));
                unchecked.extend(bare.filter_map(|g| Some(format!("{}/{}", g.feature.as_deref()?, g.behavior.as_deref()?))));
            }
            (duties, None)
        }
        Err(refusal) => (Vec::new(), Some(format!("{}: {}", refusal.kind, refusal.message))),
    };
    let mut verify = json!({"acceptance": "unverified", "duties": duties, "quick": quick});
    if let Some(gap) = gap {
        verify["gap"] = Value::String(gap);
    }
    if !unchecked.is_empty() {
        verify["unchecked"] = json!(unchecked);
    }
    Some(verify)
}

pub(crate) fn cap_verify_line(verify: &Value) -> String {
    let open = verify.get("duties").and_then(Value::as_array).map_or(0, Vec::len);
    let gap = verify
        .get("gap")
        .and_then(Value::as_str)
        .map_or_else(String::new, |gap| format!(" (gap {})", gap.replace(['\r', '\n'], " ")));
    let names: Vec<&str> = verify["unchecked"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let unchecked = if names.is_empty() { String::new() } else { format!("; no check: {}", names.join(", ")) };
    let mut line = format!("verify: local result, acceptance unverified, {open} open duty(ies){gap} — bee verify affected --base <ref>{unchecked}");
    let behaviors = verify["behaviors"].as_array().map_or(&[][..], Vec::as_slice);
    for behavior in behaviors {
        let part = |key: &str| behavior[key].as_str().unwrap_or("").replace(['\r', '\n'], " ");
        line.push_str(&format!("\nacceptance unverified {}: {}", part("behavior"), part("lacks")));
    }
    if !behaviors.is_empty() {
        line.push_str("\nnext: `bee verify map --proposal <file> --apply`, then `bee verify affected --base <ref>`");
    }
    for few in verify["few_checks"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        line.push_str(&format!("\nfew checks: {}; {PROVE_EACH}: `bee verify map --proposal <file> --apply`", few.replace(['\r', '\n'], " ")));
    }
    line
}

pub(crate) fn named_records(reason: &str) -> impl Iterator<Item = &str> {
    reason
        .split_whitespace()
        .map(|token| {
            let wraps = |c: char| matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ';');
            token.trim_start_matches(wraps).trim_end_matches(|c: char| wraps(c) || c == '.')
        })
        .filter(|token| token.ends_with(RECORD) && !proof_path_is_url(token))
}

pub(crate) fn is_run_record(path: &str) -> bool {
    path.trim_start_matches("./").starts_with(".bee/verdict-runs/") && path.ends_with("/record.json")
}

pub(crate) fn false_record_refusal(root: &Path, id: &str, feature: Option<&str>, reason: &str) -> Option<String> {
    let labelled = live_proof_path(reason).filter(|path| !proof_path_is_url(path));
    let bases: [PathBuf; 2] = evidence_bases(root, feature);
    labelled.into_iter().chain(named_records(reason)).find_map(|path| {
        let found = bases.iter().map(|base| base.join(path)).find(|full| full.exists());
        let exists = found.is_some();
        let record = found.and_then(|found| record_at(&if found.is_dir() { found.join(RECORD) } else { found }));
        let Some(record) = record else {
            let why = if exists { format!("is not a {SCHEMA} record") } else { "does not exist".to_string() };
            return (labelled != Some(path) && is_run_record(path)).then(|| {
                format!("capCell: cell \"{id}\" refused — the green:live evidence \"{path}\" {why}. {LIVE_PROOF_FIX}")
            });
        };
        let conclusion = conclusion_of(&record).unwrap_or("none");
        let claimed = self_approved(&record) && record.get("conclusion").and_then(Value::as_str) != Some(conclusion);
        let fix = if claimed {
            "It rests on a self-given approval of a map change, and a name is a claim and no approval. FIX: run one new `bee verify affected --base <ref>` and name its record."
        } else {
            "FIX: make the run pass and name its record, or state the proof result it really supports."
        };
        (!PASSING.contains(&conclusion)).then(|| {
            format!("capCell: cell \"{id}\" refused — the green:live evidence \"{path}\" is a {SCHEMA} record with the conclusion {conclusion}, so it does not show green. {fix}")
        })
    })
}

const MAP_CAP_LOCK: &str = "feature-map-cap";
const MAP_CAP_WAIT: Duration = Duration::from_secs(5);
const MAP_CAP_POLL: Duration = Duration::from_millis(50);

fn hold_map_cap(tree: &Path) -> Result<File, String> {
    let dir = crate::lock::locks_dir(tree);
    let path = dir.join(MAP_CAP_LOCK);
    let failed = |e: std::io::Error| format!("cannot lock {}: {e}", path.display());
    std::fs::create_dir_all(&dir).map_err(failed)?;
    let file = File::options().write(true).create(true).truncate(false).open(&path).map_err(failed)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if start.elapsed() < MAP_CAP_WAIT => std::thread::sleep(MAP_CAP_POLL),
            Err(TryLockError::WouldBlock) => return Err(format!("lock \"{MAP_CAP_LOCK}\" busy: another process still holds it after {} seconds", MAP_CAP_WAIT.as_secs())),
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

fn said(tree: &Path, args: &[&str]) -> Option<String> {
    let out = run_git(tree, args);
    (out.status == Some(0)).then(|| out.stdout.unwrap_or_default().trim().to_string())
}

fn clean_before(tree: &Path, file: &Saved) -> bool {
    let path = file.path.as_str();
    if run_git(tree, &["diff", "--cached", "--quiet", "--", path]).status != Some(0) {
        return false;
    }
    let held = said(tree, &["rev-parse", "-q", "--verify", &format!("HEAD:./{path}")]);
    match &file.before {
        None => held.is_none(),
        Some(bytes) => {
            let asked = format!("--path={path}");
            let now = run_git_stdin(tree, &["hash-object", &asked, "--stdin"], bytes);
            now.status == Some(0) && held.is_some_and(|held| now.stdout.unwrap_or_default().trim() == held)
        }
    }
}

enum Landed {
    Commit(String),
    Beside,
    Back(String),
}

fn land(tree: &Path, cell: &Value, files_changed: &[String], saved: &[Saved], commit_pending: bool) -> Landed {
    if said(tree, &["rev-parse", "--is-inside-work-tree"]).as_deref() != Some("true") || commit_pending {
        return Landed::Beside;
    }
    if !files_changed.is_empty() {
        let mut args = vec!["status", "--porcelain", "--"];
        args.extend(files_changed.iter().map(String::as_str));
        if said(tree, &args).is_none_or(|dirty| !dirty.is_empty()) {
            return Landed::Beside;
        }
    }
    let mut first: Vec<&Saved> = Vec::new();
    for file in saved {
        if !first.iter().any(|f| f.path == file.path) && run_git(tree, &["check-ignore", "-q", "--", &file.path]).status != Some(0) {
            first.push(file);
        }
    }
    if first.is_empty() {
        return Landed::Beside;
    }
    let back = |why: String| {
        let left = restore(tree, saved);
        Landed::Back(if left.is_empty() { why } else { format!("{why}; not put back: {}", left.join(", ")) })
    };
    if let Some(dirty) = first.iter().find(|file| !clean_before(tree, file)) {
        return back(format!("{} had changes that are not committed", dirty.path));
    }
    let paths: Vec<&str> = first.iter().map(|f| f.path.as_str()).collect();
    let mut add = vec!["add", "--"];
    add.extend(&paths);
    let added = run_git(tree, &add);
    let title = cell["title"].as_str().unwrap_or("").replace(['\r', '\n'], " ");
    let message = format!("Update the feature map for {title}\n\nbee-map: {}", cell["id"].as_str().unwrap_or(""));
    let done = if added.status == Some(0) { commit_unsigned(tree, &message, &paths) } else { added };
    if done.status != Some(0) {
        let mut reset = vec!["reset", "-q", "--"];
        reset.extend(&paths);
        run_git(tree, &reset);
        return back(format!("the commit failed: {}", done.fail_text().replace(['\r', '\n'], " ")));
    }
    Landed::Commit(said(tree, &["rev-parse", "HEAD"]).unwrap_or_default())
}

fn log_decided(store: &Path, tree: &Path, cell: &Value, files_changed: &[String]) -> Result<(), String> {
    let gates = lane_record_gates(store, cell.get("feature")).map_err(|_| "the gates cannot be read".to_string())?;
    let approved = match gates {
        Some(gates) => matches!(gates.get("execution"), Some(Value::Bool(true))),
        None => default_gate_approved(store, "execution").map_err(|_| "the gates cannot be read".to_string())?,
    };
    if !approved {
        return Ok(());
    }
    let Some(draft) = draft_for(tree, cell, files_changed)? else { return Ok(()) };
    for (token, why) in decided_for(tree, &draft) {
        let rationale = format!("cell {} of an approved execution gate", cell["id"].as_str().unwrap_or(""));
        log_decision(store, &format!("{token}: {why}"), &rationale, &["verify", "feature-map"]).map_err(|_| format!("the decision for {token} cannot be logged"))?;
    }
    Ok(())
}

fn changed_paths(files_changed: &[Value]) -> Vec<String> {
    files_changed
        .iter()
        .filter_map(Value::as_str)
        .map(|f| f.trim().trim_start_matches("./").to_string())
        .filter(|f| !f.is_empty())
        .collect()
}

pub(crate) fn cap_map_started(tree: &Path, cell: &Value, files_changed: &[Value]) -> Option<Value> {
    draft_for(tree, cell, &changed_paths(files_changed)).ok().flatten()?;
    Some(json!({"actions": [], "files": [], "commit": null, "pending": STARTED}))
}

pub(crate) fn cap_map(store: &Path, tree: &Path, cell: &Value, files_changed: &[Value], report_map: Option<&Value>, commit_pending: bool) -> Option<Value> {
    let files = changed_paths(files_changed);
    let held = match hold_map_cap(tree) {
        Ok(held) => held,
        Err(why) => return Some(json!({"actions": [], "files": [], "commit": null, "pending": why})),
    };
    let unlogged = log_decided(store, tree, cell, &files).err();
    let applied = apply_for_cell(tree, cell, &files, report_map);
    let waiting: Vec<String> = applied.pending.into_iter().chain(unlogged).collect();
    let mut pending = (!waiting.is_empty()).then(|| waiting.join("; "));
    let mut commit = None;
    let mut written = applied.files;
    if !applied.saved.is_empty() {
        match land(tree, cell, &files, &applied.saved, commit_pending) {
            Landed::Commit(sha) => commit = Some(sha),
            Landed::Beside => {}
            Landed::Back(why) => {
                written.clear();
                pending = Some(why);
            }
        }
    }
    drop(held);
    if applied.actions.is_empty() && written.is_empty() && pending.is_none() {
        return None;
    }
    written.sort();
    written.dedup();
    let landed = !written.is_empty();
    let actions: Vec<Value> = applied.actions.into_iter().map(|a| json!(Action { written: a.written && landed, ..a })).collect();
    let mut map = json!({"actions": actions, "files": written, "commit": commit, "pending": pending});
    if !applied.dead_checks.is_empty() {
        map["gaps"] = json!(applied.dead_checks);
    }
    Some(map)
}

pub(crate) fn cap_map_line(map: &Value) -> String {
    if let Some(why) = map["pending"].as_str() {
        return format!("feature map: pending — {}", why.replace(['\r', '\n'], " "));
    }
    let count = map["files"].as_array().map_or(0, Vec::len);
    match map["commit"].as_str() {
        Some(sha) => format!("feature map: {count} file(s) committed as {}", sha.get(..9).unwrap_or(sha)),
        None if count > 0 => format!("feature map: {count} file(s) written, not committed"),
        None => "feature map: no change".to_string(),
    }
}
