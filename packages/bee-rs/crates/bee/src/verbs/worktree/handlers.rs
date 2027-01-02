// `worktree new` / `worktree merge` and routing
//
// Split out of the single 4.2k-line verbs/worktree.rs. Code unchanged; only module placement and item visibility moved.
#![allow(unused_imports)]

use super::*;
use crate::config_layers::Layer;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_roots_core, Resolution};
use crate::verbs::reservations::{js_numberify, js_trim, now_iso, parse_flags, FlagV, Flags};
use crate::verbs::workspace_store as ws;
use crate::verbs::{emit_no_root_error, record_timing};
use crate::{jsjson, lock};
use serde_json::{json, Map, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::process::ExitCode;
use std::time::Instant;
use crate::session_identity::{locate_caller, read_caller_session_cwd, CallerSession};

// ─── worktree new / merge ─────────────────────────────────────────────────

fn plan_is_approved(main_root: &Path, id: &str) -> Result<(), String> {
    resolve_worktree_by_id(main_root, id)
        .and_then(|worktree| resolve_worktree_feature(&worktree).feature)
        .and_then(|feature| crate::verbs::state_group::plan_changed_refusal(main_root, &feature))
        .map_or(Ok(()), Err)
}

fn config_is_clear(main_root: &Path) -> Result<(), String> {
    let global = crate::config_layers::global_config_dir();
    for layer in [Layer::Global, Layer::Tracked, Layer::Local] {
        let Some(file) = layer.path(main_root, global.as_deref()) else { continue };
        if let Err(why) = crate::fsutil::strict_object(&file) {
            let shown = crate::path_identity::strip_root_lexical(&file, main_root).map_or_else(|| file.display().to_string(), |inside| format!("{} of the main checkout", inside.display()));
            return Err(format!("[WORKTREE_MERGE_CONFIG_UNREADABLE] bee cannot read {shown}, so it does not know which doors guard the merge: it {why}. FIX: repair the file, then merge again"));
        }
    }
    Ok(())
}

pub(crate) fn bool_flag_ok(flags: &Flags, name: &str) -> bool {
    match flags.get(name) {
        None | Some(FlagV::Present) => true,
        Some(FlagV::S(s)) => s == "true" || s == "false",
    }
}

/// `flags.x === true` — a bare `--x` or an explicit `--x=true`.
pub(crate) fn bool_flag_true(flags: &Flags, name: &str) -> bool {
    match flags.get(name) {
        Some(FlagV::Present) => true,
        Some(FlagV::S(s)) => s == "true",
        None => false,
    }
}

pub(crate) fn parse_merge_flags(tokens: &[&str]) -> Option<(Flags, bool)> {
    let entry = crate::catalog::resolve(&["worktree", "merge"])?.0;
    let mut filled: Vec<&str> = Vec::with_capacity(tokens.len() + 1);
    for (i, token) in tokens.iter().enumerate() {
        filled.push(token);
        let Some(name) = token.strip_prefix("--") else { continue };
        let alone = crate::verbs::reservations::FLAG_ALONE_BOOLEANS.contains(&name);
        let has_value = tokens.get(i + 1).is_some_and(|next| !next.starts_with("--"));
        if !alone && !has_value && entry.is_boolean(name) {
            filled.push("true");
        }
    }
    parse_flags(&filled)
}

pub(crate) fn canonical_path_str(path: &Path) -> Result<String, String> {
    dunce::canonicalize(path)
        .map(|c| c.to_string_lossy().into_owned())
        .map_err(|e| format!("cannot canonicalize path {}: {}", path.display(), e))
}

pub(crate) fn build_session_transition_with_session_id(
    operation: &str,
    source_cwd: &Path,
    target_cwd: &Path,
    worktree_id: &str,
    feature: Option<&str>,
    continuation: Option<Value>,
    pi_session_id: Option<&str>,
) -> Result<Value, String> {
    let source_canon = canonical_path_str(source_cwd)?;
    let target_canon = canonical_path_str(target_cwd)?;
    Ok(json!({
        "schemaVersion": 1,
        "operation": operation,
        "sourceCwd": source_canon,
        "targetCwd": target_canon,
        "worktreeId": worktree_id,
        "feature": feature.map_or(Value::Null, |f| json!(f)),
        "piSessionId": pi_session_id.map_or(Value::Null, |id| json!(id)),
        "continuation": continuation.unwrap_or(Value::Null),
    }))
}

pub(crate) fn build_session_transition(
    operation: &str,
    source_cwd: &Path,
    target_cwd: &Path,
    worktree_id: &str,
    feature: Option<&str>,
    continuation: Option<Value>,
) -> Result<Value, String> {
    let pi_session_id = std::env::var("PI_SESSION_ID")
        .ok()
        .filter(|s| !s.is_empty());
    build_session_transition_with_session_id(
        operation,
        source_cwd,
        target_cwd,
        worktree_id,
        feature,
        continuation,
        pi_session_id.as_deref(),
    )
}

pub(crate) fn build_merge_continuation(
    no_cleanup: bool,
    skip_uat: bool,
    queue_wait_ms: Option<f64>,
) -> Value {
    let queue_wait_val = match queue_wait_ms {
        Some(ms) => {
            if ms.fract() == 0.0 && ms >= 0.0 && ms <= (u64::MAX as f64) {
                json!(ms as u64)
            } else {
                json!(ms)
            }
        }
        None => Value::Null,
    };
    json!({
        "operation": "merge-worktree",
        "noCleanup": no_cleanup,
        "skipUat": skip_uat,
        "queueWaitMs": queue_wait_val,
    })
}

pub(crate) fn format_pi_transition_marker(transition: &Value) -> Option<String> {
    if transition.get("piSessionId").and_then(|v| v.as_str()).is_some() {
        serde_json::to_string(transition)
            .ok()
            .map(|s| format!("@@BEE_SESSION_TRANSITION@@ {s}"))
    } else {
        None
    }
}

pub(crate) fn emit_pi_transition_marker_if_present(transition: &Value) {
    if let Some(marker) = format_pi_transition_marker(transition) {
        eprintln!("{marker}");
    }
}

pub(crate) fn build_instruction_for_runtime(
    runtime: Option<&str>,
    operation: &str,
    target: &str,
    worktree_id: Option<&str>,
) -> String {
    match runtime {
        Some("pi") => format!("Pi moves this session to {target} when this turn settles."),
        Some("claude") => match operation {
            "enter-worktree" => format!("Call EnterWorktree with path={target}."),
            "exit-worktree" => "Call ExitWorktree with action=keep.".to_string(),
            "exit-worktree-before-merge" => {
                let id = worktree_id.unwrap_or_default();
                format!("Call ExitWorktree with action=keep, then run bee worktree merge --id {id} from {target}.")
            }
            _ => format!("Open a session at {target}."),
        },
        Some("codex") => format!("Ask the user to type /cd {target}, then send any message to continue."),
        _ => format!("Open a session at {target}."),
    }
}

pub(crate) fn build_instruction(
    caller: Option<&CallerSession>,
    operation: &str,
    target: &str,
    worktree_id: Option<&str>,
) -> String {
    build_instruction_for_runtime(caller.map(|c| c.runtime.as_str()), operation, target, worktree_id)
}

pub(crate) fn enter_worktree_core(
    control_root: &Path,
    source_root: &Path,
    id: &str,
    caller: Option<&CallerSession>,
) -> Result<(Value, String), String> {
    let control_canon = dunce::canonicalize(control_root)
        .map_err(|e| format!("cannot canonicalize control root {}: {}", control_root.display(), e))?;
    let source_canon = dunce::canonicalize(source_root)
        .map_err(|e| format!("cannot canonicalize source root {}: {}", source_root.display(), e))?;

    let grants = read_grants_strict(&control_canon.join(".bee"))
        .ok_or_else(|| "cannot read worktree grants".to_string())?;
    if grants.get(id) != Some(&Value::Bool(true)) {
        return Err(format!(
            "no granted worktree found for id \"{id}\". Run \"bee worktree list\" to see granted worktrees."
        ));
    }
    let target_root = resolve_worktree_by_id(&control_canon, id).ok_or_else(|| {
        format!(
            "no matching, bidirectionally-valid git worktree link was found for id \"{id}\"."
        )
    })?;

    if crate::path_identity::canonical_paths_equal(&target_root, &source_canon) {
        return Err(format!(
            "cannot enter worktree \"{id}\": target directory is identical to source directory"
        ));
    }

    let feature_info = resolve_worktree_feature(&target_root);
    let feature = feature_info.feature;
    let transition = build_session_transition(
        "enter-worktree",
        &source_canon,
        &target_root,
        id,
        feature.as_deref(),
        None,
    )?;
    let mut result = Map::new();
    result.insert("ok".into(), json!(true));
    result.insert("id".into(), json!(id));
    result.insert("worktreeRoot".into(), json!(p(&target_root)));
    if let Some(ref f) = feature {
        result.insert("feature".into(), json!(f));
    }
    result.insert("sessionTransition".into(), transition);
    result.insert(
        "sessionRuntime".into(),
        caller.map_or(Value::Null, |c| json!(c.runtime)),
    );
    let instruction = build_instruction(
        caller,
        "enter-worktree",
        &p(&target_root),
        Some(id),
    );
    result.insert("instruction".into(), json!(&instruction));

    let stay_desc = if crate::path_identity::canonical_paths_equal(&source_canon, &control_canon) {
        "this session stays on main until relocated."
    } else {
        "this session stays in the worktree until relocated."
    };
    let text = format!(
        "Session transition intent emitted for worktree \"{id}\" (feature: \"{}\"): target at {}.\nOpen next session with cwd={} — {stay_desc}\n{instruction}",
        feature.as_deref().unwrap_or(id),
        p(&target_root),
        p(&target_root)
    );
    Ok((Value::Object(result), text))
}

pub(crate) fn run_enter(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(&flags, &["id"]) {
        return None;
    }
    let id = match flags.get("id") {
        Some(FlagV::S(s)) if !s.is_empty() => s.clone(),
        _ => return None,
    };
    let ctx = match prelude("worktree enter", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    let (control_root, source_root) = match ctx.kind {
        "ordinary" => (ctx.work_root.clone(), ctx.work_root.clone()),
        "linked-valid" => {
            let main_root = match ctx.main_root.as_deref() {
                Some(r) => r.to_path_buf(),
                None => return Some(ctx.fail("Cannot resolve main checkout root")),
            };
            (main_root, ctx.work_root.clone())
        }
        _ => {
            return Some(ctx.fail(&format!(
                "\"bee worktree enter\" must be run from inside the main checkout or a linked worktree, not a \"{}\" checkout — run it from a granted repository root to switch to a worktree.",
                ctx.kind
            )));
        }
    };
    let caller = locate_caller();
    match enter_worktree_core(&control_root, &source_root, &id, caller.as_ref()) {
        Ok((result, text)) => {
            if let Some(transition) = result.get("sessionTransition") {
                emit_pi_transition_marker_if_present(transition);
            }
            Some(ctx.emit(&result, &text))
        }
        Err(err) => Some(ctx.fail(&err)),
    }
}

pub(crate) fn maybe_record_waiting_on(
    main_root: &Path,
    feature: Option<&str>,
    target_path: &Path,
    caller: Option<&CallerSession>,
) {
    let Some(caller) = caller else { return };
    if caller.runtime != "codex" {
        return;
    }
    let subject = p(target_path);

    let workflows = match crate::verbs::workflow_store::list_workflows(main_root) {
        Ok(wfs) => wfs,
        Err(_) => {
            eprintln!("warning: cannot list workflows to record waiting-on question for session {}", caller.id);
            return;
        }
    };

    let wf_opt = feature
        .and_then(|f| crate::verbs::workflow_store::find_live_workflow(&workflows, f));

    let wf_id = match wf_opt {
        Some(wf) => crate::verbs::workflow_store::wf_id(wf),
        None => {
            match crate::verbs::state_group::resolve_waiting_on_target(
                main_root,
                "worktree",
                None,
                false,
                Some(&caller.id),
            ) {
                Ok(Some((id, _))) => id,
                _ => {
                    eprintln!("warning: cannot record waiting-on question for session {}: no live workflow found", caller.id);
                    return;
                }
            }
        }
    };

    if let Err(e) = crate::verbs::workflow_store::set_workflow_waiting_on(
        main_root,
        &wf_id,
        "question",
        &subject,
        &caller.id,
    ) {
        eprintln!("warning: cannot record waiting-on question for session {}: {:?}", caller.id, e);
    } else {
        if let Some(f) = feature {
            let _ = crate::verbs::workflow_store::rebuild_lane_projection(main_root, f);
        }
        let _ = crate::verbs::workflow_store::rebuild_state_projection(main_root);
    }
}

pub(crate) fn linked_worktree_exit_core(
    worktree_root: &Path,
    current_id: &str,
    main_root: &Path,
    passed_id: Option<&str>,
    caller: Option<&CallerSession>,
) -> Result<(Value, String), String> {
    if let Some(pid) = passed_id
        && pid != current_id {
            return Err(format!(
                "cannot exit worktree \"{pid}\" from inside worktree \"{current_id}\" — omit --id to exit the active worktree, or run from the main checkout"
            ));
        }
    let grants = read_grants_strict(&main_root.join(".bee"))
        .ok_or_else(|| "cannot read worktree grants".to_string())?;
    if grants.get(current_id) != Some(&Value::Bool(true)) {
        return Err(format!(
            "no granted worktree found for id \"{current_id}\". Run \"bee worktree list\" from the main checkout to see granted worktrees."
        ));
    }
    if resolve_worktree_by_id(main_root, current_id).is_none() {
        return Err(format!(
            "no granted worktree found for id \"{current_id}\". Run \"bee worktree list\" from the main checkout to see granted worktrees."
        ));
    }

    let feature_info = resolve_worktree_feature(worktree_root);
    let feature = feature_info.feature;
    let transition = build_session_transition(
        "exit-worktree",
        worktree_root,
        main_root,
        current_id,
        feature.as_deref(),
        None,
    )?;

    maybe_record_waiting_on(main_root, feature.as_deref(), main_root, caller);

    let mut result = Map::new();
    result.insert("ok".into(), json!(true));
    result.insert("id".into(), json!(current_id));
    result.insert("worktreeRoot".into(), json!(p(worktree_root)));
    result.insert("mainRoot".into(), json!(p(main_root)));
    if let Some(ref f) = feature {
        result.insert("feature".into(), json!(f));
    }
    result.insert("sessionTransition".into(), transition);
    result.insert(
        "sessionRuntime".into(),
        caller.map_or(Value::Null, |c| json!(c.runtime)),
    );
    let instruction = build_instruction(
        caller,
        "exit-worktree",
        &p(main_root),
        Some(current_id),
    );
    result.insert("instruction".into(), json!(&instruction));

    let text = format!(
        "Session transition intent emitted for worktree \"{current_id}\" (feature: \"{}\"): return to main checkout at {}.\nSwitch session to cwd={} — this session stays in the worktree until relocated.\n{instruction}",
        feature.as_deref().unwrap_or(current_id),
        p(main_root),
        p(main_root)
    );
    Ok((Value::Object(result), text))
}

pub(crate) fn main_checkout_worktree_exit_core(
    main_root: &Path,
    id: &str,
    caller: Option<&CallerSession>,
) -> Result<(Value, String), String> {
    let grants = read_grants_strict(&main_root.join(".bee"))
        .ok_or_else(|| "cannot read worktree grants".to_string())?;
    if grants.get(id) != Some(&Value::Bool(true)) {
        return Err(format!(
            "no granted worktree found for id \"{id}\". Run \"bee worktree list\" from the main checkout to see granted worktrees."
        ));
    }
    let target_root = resolve_worktree_by_id(main_root, id).ok_or_else(|| {
        format!("no granted worktree found for id \"{id}\". Run \"bee worktree list\" from the main checkout to see granted worktrees.")
    })?;

    let caller_sess = caller.ok_or_else(|| {
        format!("no calling session sits in worktree \"{id}\"")
    })?;
    let caller_cwd_str = read_caller_session_cwd(main_root, &caller_sess.id).ok_or_else(|| {
        format!("no calling session sits in worktree \"{id}\"")
    })?;
    let caller_cwd_path = Path::new(&caller_cwd_str);
    let caller_canon = dunce::canonicalize(caller_cwd_path)
        .map_err(|e| format!("cannot canonicalize caller cwd {}: {}", caller_cwd_path.display(), e))?;
    let target_canon = dunce::canonicalize(&target_root)
        .map_err(|e| format!("cannot canonicalize worktree root {}: {}", target_root.display(), e))?;
    if !caller_canon.starts_with(&target_canon) {
        return Err(format!("no calling session sits in worktree \"{id}\""));
    }

    let feature_info = resolve_worktree_feature(&target_root);
    let feature = feature_info.feature;
    let transition = build_session_transition(
        "exit-worktree",
        &caller_canon,
        main_root,
        id,
        feature.as_deref(),
        None,
    )?;

    maybe_record_waiting_on(main_root, feature.as_deref(), main_root, Some(caller_sess));

    let mut result = Map::new();
    result.insert("ok".into(), json!(true));
    result.insert("id".into(), json!(id));
    result.insert("worktreeRoot".into(), json!(p(&target_canon)));
    result.insert("mainRoot".into(), json!(p(main_root)));
    if let Some(ref f) = feature {
        result.insert("feature".into(), json!(f));
    }
    result.insert("sessionTransition".into(), transition);
    result.insert("sessionRuntime".into(), json!(caller_sess.runtime));
    let instruction = build_instruction(
        Some(caller_sess),
        "exit-worktree",
        &p(main_root),
        Some(id),
    );
    result.insert("instruction".into(), json!(&instruction));

    let text = format!(
        "Session transition intent emitted for worktree \"{id}\" (feature: \"{}\"): return to main checkout at {}.\nSwitch session to cwd={} — this session stays in the worktree until relocated.\n{instruction}",
        feature.as_deref().unwrap_or(id),
        p(main_root),
        p(main_root)
    );
    Ok((Value::Object(result), text))
}

pub(crate) fn exit_worktree_core(
    control_root: &Path,
    source_root: &Path,
    passed_id: Option<&str>,
    current_id: Option<&str>,
    caller: Option<&CallerSession>,
) -> Result<(Value, String), String> {
    let control_canon = dunce::canonicalize(control_root)
        .map_err(|e| format!("cannot canonicalize control root {}: {}", control_root.display(), e))?;
    let source_canon = dunce::canonicalize(source_root)
        .map_err(|e| format!("cannot canonicalize source root {}: {}", source_root.display(), e))?;

    let is_main = crate::path_identity::canonical_paths_equal(&source_canon, &control_canon);
    if is_main {
        let id = match passed_id {
            Some(id) if !id.is_empty() => id,
            _ => {
                return Err(
                    "\"bee worktree exit\" requires --id <worktree-id> when run from the main checkout. Run \"bee worktree list\" to see granted worktrees."
                        .to_string(),
                );
            }
        };
        main_checkout_worktree_exit_core(&control_canon, id, caller)
    } else {
        let auto_id;
        let cid = match current_id {
            Some(id) => id,
            None => {
                if let Ok(rev_raw) = std::fs::read_to_string(source_canon.join(".git")) {
                    if let Some(pointer) = parse_gitdir_pointer(js_trim(&rev_raw)) {
                        let p_git = Path::new(pointer);
                        if let Some(name) = p_git.file_name().and_then(|n| n.to_str()) {
                            auto_id = name.to_string();
                            &auto_id
                        } else {
                            return Err("Worktree has no git-verified id".to_string());
                        }
                    } else {
                        return Err("Worktree has no git-verified id".to_string());
                    }
                } else {
                    return Err("Worktree has no git-verified id".to_string());
                }
            }
        };
        linked_worktree_exit_core(&source_canon, cid, &control_canon, passed_id, caller)
    }
}

pub(crate) fn run_exit_with_caller(
    flags: Flags,
    use_json: bool,
    t0: Instant,
    caller: Option<&CallerSession>,
) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(&flags, &["id"]) {
        return None;
    }
    let passed_id = match flags.get("id") {
        Some(FlagV::S(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return None,
        None => None,
    };
    let ctx = match prelude("worktree exit", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    let (control_root, source_root) = match ctx.kind {
        "ordinary" => (ctx.work_root.clone(), ctx.work_root.clone()),
        "linked-valid" => {
            let main_root = match ctx.main_root.as_deref() {
                Some(r) => r.to_path_buf(),
                None => return Some(ctx.fail("Cannot resolve main checkout root")),
            };
            (main_root, ctx.work_root.clone())
        }
        _ => {
            return Some(ctx.fail(&format!(
                "\"bee worktree exit\" must be run from inside the main checkout or a linked worktree, not a \"{}\" checkout.",
                ctx.kind
            )));
        }
    };
    match exit_worktree_core(
        &control_root,
        &source_root,
        passed_id.as_deref(),
        ctx.id.as_deref(),
        caller,
    ) {
        Ok((result, text)) => {
            if let Some(transition) = result.get("sessionTransition") {
                emit_pi_transition_marker_if_present(transition);
            }
            Some(ctx.emit(&result, &text))
        }
        Err(err) => Some(ctx.fail(&err)),
    }
}

pub(crate) fn run_exit(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let caller = locate_caller();
    run_exit_with_caller(flags, use_json, t0, caller.as_ref())
}

pub(crate) fn linked_worktree_merge_core(
    worktree_root: &Path,
    current_id: &str,
    main_root: &Path,
    passed_id: Option<&str>,
    no_cleanup: bool,
    skip_uat: bool,
    queue_wait_ms: Option<f64>,
    caller: Option<&CallerSession>,
) -> Result<(Value, String), String> {
    if let Some(pid) = passed_id
        && pid != current_id {
            return Err(format!(
                "cannot merge worktree \"{pid}\" from inside worktree \"{current_id}\" — omit --id to merge the active worktree, or run from the main checkout"
            ));
        }
    let grants = read_grants_strict(&main_root.join(".bee"))
        .ok_or_else(|| "cannot read worktree grants".to_string())?;
    if grants.get(current_id) != Some(&Value::Bool(true)) {
        return Err(format!(
            "no granted worktree found for id \"{current_id}\". Run \"bee worktree list\" from the main checkout to see granted worktrees."
        ));
    }

    let feature_info = resolve_worktree_feature(worktree_root);
    let feature = feature_info.feature;
    let continuation = build_merge_continuation(no_cleanup, skip_uat, queue_wait_ms);
    let transition = build_session_transition(
        "exit-worktree-before-merge",
        worktree_root,
        main_root,
        current_id,
        feature.as_deref(),
        Some(continuation),
    )?;

    let mut result = Map::new();
    result.insert("ok".into(), json!(true));
    result.insert("id".into(), json!(current_id));
    result.insert("worktreeRoot".into(), json!(p(worktree_root)));
    result.insert("mainRoot".into(), json!(p(main_root)));
    if let Some(ref f) = feature {
        result.insert("feature".into(), json!(f));
    }
    result.insert("sessionTransition".into(), transition);
    result.insert(
        "sessionRuntime".into(),
        caller.map_or(Value::Null, |c| json!(c.runtime)),
    );
    let instruction = build_instruction(
        caller,
        "exit-worktree-before-merge",
        &p(main_root),
        Some(current_id),
    );
    result.insert("instruction".into(), json!(&instruction));

    let text = format!(
        "Session transition intent emitted for worktree \"{current_id}\" (feature: \"{}\"): return to main checkout at {}.\nSwitch session to cwd={} to run merge — this session stays in the worktree until relocated.\n{instruction}",
        feature.as_deref().unwrap_or(current_id),
        p(main_root),
        p(main_root)
    );
    Ok((Value::Object(result), text))
}

pub(crate) fn check_merge_exit_before_merge(
    main_root: &Path,
    id: &str,
    no_cleanup: bool,
    skip_uat: bool,
    queue_wait_ms: Option<f64>,
    caller: Option<&CallerSession>,
) -> Result<Option<(Value, String)>, String> {
    let Some(caller_sess) = caller else {
        return Ok(None);
    };
    let caller_cwd_str = match read_caller_session_cwd(main_root, &caller_sess.id) {
        Some(cwd) => cwd,
        None => return Ok(None),
    };
    let target_root = match resolve_worktree_by_id(main_root, id) {
        Some(r) => r,
        None => return Ok(None),
    };
    let caller_cwd_path = Path::new(&caller_cwd_str);
    let caller_canon = dunce::canonicalize(caller_cwd_path)
        .map_err(|e| format!("cannot canonicalize caller cwd {}: {}", caller_cwd_path.display(), e))?;
    let target_canon = dunce::canonicalize(&target_root)
        .map_err(|e| format!("cannot canonicalize target root {}: {}", target_root.display(), e))?;
    if !caller_canon.starts_with(&target_canon) {
        return Ok(None);
    }

    let continuation = build_merge_continuation(no_cleanup, skip_uat, queue_wait_ms);
    let feature_info = resolve_worktree_feature(&target_root);
    let feature = feature_info.feature;
    let transition = build_session_transition(
        "exit-worktree-before-merge",
        &caller_canon,
        main_root,
        id,
        feature.as_deref(),
        Some(continuation),
    )?;

    maybe_record_waiting_on(main_root, feature.as_deref(), main_root, Some(caller_sess));

    let mut result = Map::new();
    result.insert("ok".into(), json!(true));
    result.insert("id".into(), json!(id));
    result.insert("worktreeRoot".into(), json!(p(&target_canon)));
    result.insert("mainRoot".into(), json!(p(main_root)));
    if let Some(ref f) = feature {
        result.insert("feature".into(), json!(f));
    }
    result.insert("sessionTransition".into(), transition);
    result.insert("sessionRuntime".into(), json!(caller_sess.runtime));
    let instruction = build_instruction(
        Some(caller_sess),
        "exit-worktree-before-merge",
        &p(main_root),
        Some(id),
    );
    result.insert("instruction".into(), json!(&instruction));

    let text = format!(
        "Session transition intent emitted for worktree \"{id}\" (feature: \"{}\"): return to main checkout at {}.\nSwitch session to cwd={} to run merge — this session stays in the worktree until relocated.\nThe merge did NOT run yet.\n{instruction}",
        feature.as_deref().unwrap_or(id),
        p(main_root),
        p(main_root)
    );
    Ok(Some((Value::Object(result), text)))
}

pub(crate) fn run_new(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(&flags, &["feature", "base-ref", "with-companion"]) {
        return None;
    }
    if !bool_flag_ok(&flags, "with-companion") {
        return None; // validate() rejects a non-boolean value first
    }
    let with_companion = bool_flag_true(&flags, "with-companion");
    // requireFlag(flags, 'feature') runs before the resolution check.
    let feature = match flags.get("feature") {
        Some(FlagV::S(s)) if !s.is_empty() => s.clone(),
        _ => return None,
    };
    // `flags['base-ref'] !== undefined ? String(flags['base-ref']) : undefined`
    // — a bare `--base-ref` stringifies `true` into a ref name; unproven here.
    let base_ref: Option<String> = match flags.get("base-ref") {
        Some(FlagV::S(s)) => Some(s.clone()),
        Some(FlagV::Present) => return None,
        None => None,
    };

    let ctx = match prelude("worktree new", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    if ctx.kind != "ordinary" {
        return Some(ctx.fail(&format!(
            "\"bee worktree new\" must be run from inside the main checkout, not a \"{}\" checkout — run it from the main repo root, then open your next session inside the created worktree.",
            ctx.kind
        )));
    }
    let main_root = ctx.work_root.clone();

    // wcg-3 (D1a/D3/D4): the shared-nested-checkout guard, whole. Fires BEFORE
    // any mutation, hard fail-closed with no override (D3), and teaches the
    // paved road (D4 — a NEW companion-mounted worktree, never an in-place
    // conversion). Both of its shapes now run natively: the marker-verified
    // companion mount comes from THE write guard's own
    // `resolveVerifiedCompanionMountReal` and the nested-`.git` down-scan from
    // crate::nested_checkout (which is the only thing that module holds — see
    // its header for why the predicates are imported rather than re-derived).
    //
    // `!withCompanion && …` short-circuits in the .mjs, so `--with-companion`
    // never even runs the scan: the guard exists to push a caller toward that
    // flag, and is never a refusal for someone who already passed it.
    //
    // A solo checkout stays a pure no-op (D6): nobody else live, no scan.
    let main_root_s = p(&main_root);
    let ctrl_root = crate::verbs::reservations::control_root_for(&main_root_s).ok()?;
    let session_id = crate::verbs::reservations::resolve_session_id(None, &ctrl_root).ok()?;
    if !with_companion
        && let Err(msg) = check_shared_nested_checkout_guard(
            &main_root,
            &ctrl_root,
            session_id.as_deref(),
            &feature,
        )
    {
        return Some(ctx.fail(&msg));
    }

    // worktree-companion-hook: resolved HERE from readConfig(mainRoot).commands
    // and passed down as plain strings (worktree-store.mjs stays zero-deps),
    // and refused HERE — before any worktree is created — rather than surfacing
    // later as a confusing symlink failure.
    let mut companion_start: Option<String> = None;
    let mut companion_mount: Option<String> = None;
    if with_companion {
        let commands = read_worktree_commands(&main_root)?; // corrupt config -> Node
        companion_start = commands.companion_start;
        companion_mount = commands.companion_mount;
        if companion_start.is_none() {
            return Some(ctx.fail(
                "--with-companion requires commands.worktree_companion_start to be set in .bee/config.json.",
            ));
        }
        if companion_mount.is_none() {
            return Some(ctx.fail(
                "--with-companion requires commands.worktree_companion_mount to be set in .bee/config.json.",
            ));
        }
    }

    let mut lock_busy: Option<String> = None;
    let created = match create_feature_worktree(
        &main_root,
        &feature,
        base_ref.as_deref(),
        CompanionSpec {
            start_command: companion_start.as_deref(),
            mount_path: companion_mount.as_deref(),
        },
        &mut lock_busy,
    ) {
        Ok(c) => c,
        Err(CErr::Refuse(message)) => return Some(ctx.fail(&message)),
        Err(CErr::Ex) => {
            let message = lock_busy?;
            return Some(ctx.fail(&message))
        },
    };

    // GH #31 (wux-1): the explicit session-boundary next step.
    let next_step = format!(
        "Open a new session with cwd={} to work the \"{feature}\" feature there — this session stays on main. Merge back later with \"bee worktree merge --id {}\".",
        p(&created.worktree_root),
        created.id
    );
    let caller = locate_caller();
    let (result, text) = match new_worktree_transition_result_and_text(
        &feature,
        &created,
        &next_step,
        &main_root,
        caller.as_ref(),
    ) {
        Ok(pair) => pair,
        Err(err) => return Some(ctx.fail(&err)),
    };
    if let Some(transition) = result.get("sessionTransition") {
        emit_pi_transition_marker_if_present(transition);
    }
    Some(ctx.emit(&Value::Object(result), &text))
}

pub(crate) fn new_worktree_transition_result_and_text(
    feature: &str,
    created: &Created,
    next_step: &str,
    main_root: &Path,
    caller: Option<&CallerSession>,
) -> Result<(Map<String, Value>, String), String> {
    let (mut result, text) = new_result_and_text(feature, created, next_step);
    let transition = build_session_transition(
        "enter-worktree",
        main_root,
        &created.worktree_root,
        &created.id,
        Some(feature),
        None,
    )?;
    result.insert("sessionTransition".into(), transition);
    result.insert(
        "sessionRuntime".into(),
        caller.map_or(Value::Null, |c| json!(c.runtime)),
    );
    let instruction = build_instruction(
        caller,
        "enter-worktree",
        &p(&created.worktree_root),
        Some(&created.id),
    );
    result.insert("instruction".into(), json!(instruction));
    let text = format!("{text}\n{instruction}");
    Ok((result, text))
}

/// bee.mjs handleWorktreeNew's result/text, split out the same way
/// `merge_text_lines` is: it needs only `feature`, the `Created` answer, and
/// the already-formatted `next_step` line, never a live `ctx`/cwd — so it is
/// directly unit-testable without standing up a real linked worktree.
pub(crate) fn new_result_and_text(feature: &str, created: &Created, next_step: &str) -> (Map<String, Value>, String) {
    let mut result = Map::new();
    result.insert("id".into(), json!(created.id));
    result.insert("worktreeRoot".into(), json!(p(&created.worktree_root)));
    result.insert("branch".into(), json!(created.branch));
    result.insert(
        "baseRef".into(),
        created.base_ref.clone().map_or(Value::Null, Value::String),
    );
    result.insert(
        "baseRefSha".into(),
        created.base_ref_sha.clone().map_or(Value::Null, Value::String),
    );
    result.insert("skillsSync".into(), created.skills_sync.clone());
    // `companion: created.companion || null`.
    result.insert(
        "companion".into(),
        if js_truthy(&created.companion) {
            created.companion.clone()
        } else {
            Value::Null
        },
    );
    // review B-P2-7 / D-P3-1: carry the bootstrap report's `cellsSync` skip
    // note into `worktree new`'s own result — `run_register` already
    // surfaces it (both the map and the text), and a fresh-created worktree
    // can hit the exact same symlinked-path refusal.
    if let Some(sync) = created.bootstrap.get("cellsSync") {
        result.insert("cellsSync".into(), sync.clone());
    }
    if let Some(paseo) = &created.paseo_workspace {
        result.insert("paseoWorkspace".into(), paseo.clone());
    }
    result.insert("next_step".into(), json!(next_step));

    let skills_line = if created.skills_sync.get("applied") == Some(&Value::Bool(true)) {
        "  skills:      bee-* skill trees synced into the worktree.".to_string()
    } else {
        format!(
            "  skills:      NOT synced ({}) — bee* skills may be missing in a session opened there.",
            created
                .skills_sync
                .get("reason")
                .map(jsjson::js_to_string)
                .unwrap_or_default()
        )
    };
    let branch_line = match &created.base_ref_sha {
        Some(sha) => format!(
            "  branch:      {} (based on {}, resolved to {sha})",
            created.branch,
            jsjson::stringify(&created.base_ref.clone().map_or(Value::Null, Value::String))
        ),
        None => format!("  branch:      {}", created.branch),
    };
    let bootstrap_line = if created.bootstrap.get("created") == Some(&Value::Bool(true)) {
        format!(
            "  bootstrapped {} (phase idle, gates unapproved).",
            created
                .bootstrap
                .get("worktreeStoreRoot")
                .map(jsjson::js_to_string)
                .unwrap_or_default()
        )
    } else {
        format!(
            "  worktree .bee/state.json already existed — left untouched ({}).",
            created.bootstrap.get("reason").map(jsjson::js_to_string).unwrap_or_default()
        )
    };
    // `.filter((line) => line !== null)` — the companion line is present only
    // when a companion was actually mounted.
    let mut lines = vec![
        format!(
            "Created worktree for feature \"{feature}\": {}",
            p(&created.worktree_root)
        ),
        branch_line,
        bootstrap_line,
        skills_line,
    ];
    // review B-P2-7: the same one-line skip note `run_register` prints.
    if let Some(sync) = created.bootstrap.get("cellsSync") {
        let path = sync.get("path").map(jsjson::js_to_string).unwrap_or_default();
        let reason = sync.get("reason").map(jsjson::js_to_string).unwrap_or_default();
        lines.push(format!("  cells sync skipped — {path}: {reason}"));
    }
    if js_truthy(&created.companion) {
        let field = |k: &str| {
            created
                .companion
                .get(k)
                .map(jsjson::js_to_string)
                .unwrap_or_default()
        };
        let session = match created.companion.get("sessionId") {
            Some(v) if js_truthy(v) => format!(", session {}", jsjson::js_to_string(v)),
            _ => String::new(),
        };
        lines.push(format!(
            "  companion:   mounted at {} ({}{session}).",
            field("mountPath"),
            field("worktreePath")
        ));
    }
    if let Some(paseo) = &created.paseo_workspace {
        match (paseo.get("id").and_then(Value::as_str), paseo.get("error")) {
            (Some(id), _) => lines.push(format!("  paseo:       workspace {id}")),
            (None, error) => lines.push(format!(
                "  paseo:       workspace not registered — {}",
                error.map(jsjson::js_to_string).unwrap_or_default()
            )),
        }
    }
    lines.push(next_step.to_string());
    let text = lines.join("\n");
    (result, text)
}

/// bee.mjs's `WORKTREE_MERGE_SESSIONLESS_ID` (multisession-native-22): merge
/// has never required session identity to run solo, and lease-store only needs
/// SOME non-empty session_id string.
pub(crate) const WORKTREE_MERGE_SESSIONLESS_ID: &str = "bee-worktree-merge-sessionless";

/// readConfig(mainRoot).commands, narrowed to the five keys the worktree verbs
/// read. normalizeCommands trims every string value, drops empties, and keeps
/// `test`'s ARRAY shape distinct from its string shape — which matters,
/// because merge's verify fallback is `typeof commands.test === 'string'`, so
/// an array `test` is never spawned as one shell command.
pub(crate) struct WorktreeCommands {
    pub(crate) test_string: Option<String>,
    pub(crate) companion_start: Option<String>,
    pub(crate) companion_mount: Option<String>,
    pub(crate) companion_end: Option<String>,
}

pub(crate) fn read_worktree_commands(main_root: &Path) -> Option<WorktreeCommands> {
    let config = crate::state::read_config_raw(main_root);
    let mut out = WorktreeCommands {
        test_string: None,
        companion_start: None,
        companion_mount: None,
        companion_end: None,
    };
    let Some(Value::Object(raw)) = config.get("commands") else {
        return Some(out);
    };
    let trimmed = |key: &str| -> Option<String> {
        match raw.get(key) {
            Some(Value::String(s)) if !js_trim(s).is_empty() => Some(js_trim(s).to_string()),
            _ => None,
        }
    };
    out.test_string = trimmed("test");
    out.companion_start = trimmed("worktree_companion_start");
    out.companion_mount = trimmed("worktree_companion_mount");
    out.companion_end = trimmed("worktree_companion_end");
    Some(out)
}

/// `Number(string)` — ECMA-262 StringNumericLiteral, whole: leading/trailing
/// whitespace stripped, an empty (or all-whitespace) string is 0, `Infinity`
/// with an optional sign, the 0x/0o/0b integer literals (no sign allowed on
/// those), and the ordinary decimal grammar with an optional exponent.
/// Anything else is NaN.
///
/// This is the FULL conversion, unlike verbs/reservations.rs's
/// `js_number_flag`, which models the same grammar but returns
/// `Number.parseInt`'s answer for its own call sites.
pub(crate) fn js_string_to_number(raw: &str) -> f64 {
    let t = js_trim(raw);
    if t.is_empty() {
        return 0.0; // Number('') === 0, Number('   ') === 0
    }
    // Radix literals: no sign, at least one digit.
    if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return radix_value(rest, 16);
    }
    if let Some(rest) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return radix_value(rest, 8);
    }
    if let Some(rest) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return radix_value(rest, 2);
    }
    let (sign, body) = match t.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, t.strip_prefix('+').unwrap_or(t)),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    // [digits][.[digits]] | .digits, then optional [eE][+-]digits.
    let bytes = body.as_bytes();
    let mut i = 0usize;
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_len = i - int_start;
    let mut frac_len = 0usize;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let fs = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        frac_len = i - fs;
    }
    if int_len == 0 && frac_len == 0 {
        return f64::NAN;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        let es = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == es {
            return f64::NAN;
        }
    }
    if i != bytes.len() {
        return f64::NAN;
    }
    // Rust's f64 parser accepts exactly this grammar and rounds the same way
    // (both are correctly-rounded IEEE-754); an out-of-range literal saturates
    // to ±Infinity in both.
    body.parse::<f64>().map(|v| sign * v).unwrap_or(f64::NAN)
}

pub(crate) fn radix_value(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    let mut acc = 0.0f64;
    for c in digits.chars() {
        match c.to_digit(radix) {
            Some(d) => acc = acc * f64::from(radix) + f64::from(d),
            None => return f64::NAN,
        }
    }
    acc
}

/// wkm-1 (D1): `worktree_cleanup_on_merge` in `.bee/config.json`, read the
/// same shape `archive_on_close_enabled` reads `cells_archive_on_close`
/// (close.rs:827) — but the MEANING of "absent" flips here: a merge KEEPS
/// the worktree by default now, so an absent key reads as `false` (no
/// config opt-in), not `true`. A present-but-non-boolean value stays
/// REFUSED (`None`), same as before: a typo'd config value must never
/// resolve to cleanup running unasked, and it must never resolve to cleanup
/// being silently skipped either.
pub(crate) fn worktree_cleanup_on_merge_config(main_root: &Path) -> Option<bool> {
    match crate::state::read_config_raw(main_root).get("worktree_cleanup_on_merge") {
        None => Some(false),
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => None,
    }
}

/// wkm-1 (D1): the merge's effective cleanup decision — KEEP by default.
/// Teardown runs only when `--cleanup` was passed for this one merge, OR
/// the repo's config explicitly opts in (`worktree_cleanup_on_merge:
/// true`). `--no-cleanup` is an explicit keep and wins over BOTH of those —
/// even a config `true`. Both flags are already validated boolean-shaped by
/// the caller (`bool_flag_ok`); `None` here means the CONFIG value was
/// invalid and the merge must refuse rather than guess.
pub(crate) fn resolve_cleanup_on_merge(
    main_root: &Path,
    cleanup_flag: bool,
    no_cleanup_flag: bool,
) -> Option<bool> {
    let config_enabled = worktree_cleanup_on_merge_config(main_root)?;
    Some(!no_cleanup_flag && (cleanup_flag || config_enabled))
}

pub(crate) fn run_merge(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    let caller = locate_caller();
    run_merge_with_caller(flags, use_json, t0, caller.as_ref())
}

pub(crate) fn run_merge_with_caller(
    flags: Flags,
    use_json: bool,
    t0: Instant,
    caller: Option<&CallerSession>,
) -> Option<ExitCode> {
    if !crate::verbs::reservations::keys_known(
        &flags,
        &[
            "id",
            "cleanup",
            "no-cleanup",
            "queue-wait-ms",
            "skip-uat",
            "detached",
            "full-suite-waiver",
            "allow-unlanded",
        ],
    ) {
        return None;
    }
    // `--cleanup` (wkm-1, D1): re-armed. The default flipped to KEEP, so
    // this flag is what opts a single merge back into teardown — the same
    // one-merge opt-in `--no-cleanup` is an opt-out for.
    if !bool_flag_ok(&flags, "cleanup") {
        return None;
    }
    // `--no-cleanup` (D1a): the one-merge opt-out. A non-boolean value is
    // REFUSED outright here, never ignored and never defaulted to either
    // outcome — `bool_flag_true` would otherwise read a mis-parsed value as
    // "cleanup stays on", which is the destructive direction now that
    // cleanup is the default.
    if !bool_flag_ok(&flags, "no-cleanup") {
        return None;
    }
    // `--skip-uat` (uat-gate-before-merge D1): the one-merge opt-out of the
    // uat gate precondition. Validated the same fail-closed way as
    // `no-cleanup` — a non-boolean value refuses outright rather than
    // silently reading as either outcome.
    if !bool_flag_ok(&flags, "skip-uat") {
        return None;
    }
    // `--detached` (hwr-2 D2): opt out of exit-before-merge detection when
    // merging from the main checkout. Validated fail-closed like `no-cleanup`.
    if !bool_flag_ok(&flags, "detached") {
        return None;
    }
    // `--queue-wait-ms`: a registry `type:"number"` flag. validate() runs
    // first (typeMatches: a non-empty string whose `Number(...)` is FINITE),
    // then the handler keeps the value only when it is also POSITIVE —
    // anything else silently keeps DEFAULT_WAIT_BOUND_MS rather than refusing.
    let mut queue_wait_bound_ms = crate::integration_queue::DEFAULT_WAIT_BOUND_MS;
    match flags.get("queue-wait-ms") {
        None => {}
        // A bare `--queue-wait-ms` parses to `true`, which fails
        // typeMatches('number') — the dispatcher's own generic validate()
        // refusal, shared by every verb and not this flag's arm; it is the one
        // shape here that still returns before any output.
        Some(FlagV::Present) => return None,
        Some(FlagV::S(raw)) => {
            if js_trim(raw).is_empty() {
                return None; // validate(): `value.trim() !== ''`
            }
            let n = js_string_to_number(raw);
            if !n.is_finite() {
                return None; // validate(): `Number.isFinite(Number(value))`
            }
            if n > 0.0 {
                queue_wait_bound_ms = n;
            }
        }
    }
    let passed_id = match flags.get("id") {
        Some(FlagV::S(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return None,
        None => None,
    };
    let cleanup_flag = bool_flag_true(&flags, "cleanup");
    let no_cleanup_flag = bool_flag_true(&flags, "no-cleanup");
    let skip_uat_flag = bool_flag_true(&flags, "skip-uat");
    let detached_flag = bool_flag_true(&flags, "detached");

    let ctx = match prelude("worktree merge", use_json, t0)? {
        Pre::Go(c) => c,
        Pre::Emitted(code) => return Some(code),
    };
    let full_suite_waiver = match flags.get("full-suite-waiver") {
        None => None,
        Some(FlagV::S(reason)) if !js_trim(reason).is_empty() => Some(js_trim(reason).to_string()),
        Some(_) => {
            return Some(ctx.fail(
                "--full-suite-waiver needs a non-empty reason: bee worktree merge --id <id> --full-suite-waiver \"<why the full suite is waived>\".",
            ))
        }
    };
    let allow_unlanded = match flags.get("allow-unlanded") {
        None => None,
        Some(FlagV::S(reason)) if !js_trim(reason).is_empty() => Some(js_trim(reason).to_string()),
        Some(_) => {
            return Some(ctx.fail(
                "--allow-unlanded needs a non-empty reason: bee worktree merge --id <id> --allow-unlanded \"<why the listed paths are meant to be absent>\".",
            ))
        }
    };
    if ctx.kind == "linked-valid" {
        let worktree_root = ctx.work_root.clone();
        let current_id = match ctx.id.as_deref() {
            Some(id) => id,
            None => return Some(ctx.fail("Worktree has no git-verified id")),
        };
        let main_root = match ctx.main_root.as_deref() {
            Some(r) => r,
            None => return Some(ctx.fail("Cannot resolve main checkout root")),
        };
        let queue_wait_opt = if flags.get("queue-wait-ms").is_some() {
            Some(queue_wait_bound_ms)
        } else {
            None
        };
        match linked_worktree_merge_core(
            &worktree_root,
            current_id,
            main_root,
            passed_id.as_deref(),
            no_cleanup_flag,
            skip_uat_flag,
            queue_wait_opt,
            caller,
        ) {
            Ok((result, text)) => {
                if let Some(transition) = result.get("sessionTransition") {
                    emit_pi_transition_marker_if_present(transition);
                }
                return Some(ctx.emit(&result, &text));
            }
            Err(err) => return Some(ctx.fail(&err)),
        }
    }
    if ctx.kind != "ordinary" {
        return Some(ctx.fail(&format!(
            "\"bee worktree merge\" must be run from inside the main checkout, not a \"{}\" checkout — a worktree, including the one being merged, cannot merge itself.",
            ctx.kind
        )));
    }
    let id = match passed_id {
        Some(id) => id,
        None => {
            return Some(ctx.fail(
                "\"bee worktree merge\" requires --id <worktree-id> when run from the main checkout. Run \"bee worktree list\" to see granted worktrees."
            ));
        }
    };
    let main_root = ctx.work_root.clone();

    if !detached_flag {
        let queue_wait_opt = if flags.get("queue-wait-ms").is_some() {
            Some(queue_wait_bound_ms)
        } else {
            None
        };
        match check_merge_exit_before_merge(
            &main_root,
            &id,
            no_cleanup_flag,
            skip_uat_flag,
            queue_wait_opt,
            caller,
        ) {
            Ok(Some((result, text))) => {
                if let Some(transition) = result.get("sessionTransition") {
                    emit_pi_transition_marker_if_present(transition);
                }
                return Some(ctx.emit(&result, &text));
            }
            Ok(None) => {}
            Err(err) => return Some(ctx.fail(&err)),
        }
    }

    // wkm-1 (D1): the worktree is KEPT by default; `--cleanup` or an
    // explicit `worktree_cleanup_on_merge: true` opts a merge into
    // teardown, and `--no-cleanup` always wins as an explicit keep. This is
    // decided before the first lock, same as every other gate below, and
    // refuses (rather than guesses) on an invalid config value.
    let cleanup = resolve_cleanup_on_merge(&main_root, cleanup_flag, no_cleanup_flag)?;

    let doors = config_is_clear(&main_root)
        .and_then(|()| plan_is_approved(&main_root, &id))
        .and_then(|()| full_suite::check(&main_root, &id, full_suite_waiver.as_deref()))
        .and_then(|()| ci_door::check(&main_root, &id));
    if let Err(message) = doors {
        return Some(ctx.fail(&message));
    }

    // ── every delegation gate, decided BEFORE the first lock ──────────────
    // Campaign rule 2: lock.rs appends a `result: "acquired"` row to
    // .bee/logs/contention.jsonl on EVERY successful acquire, so a delegation
    // taken after one would leave a doubled row in the `.bee/` tree — a C1
    // break, not just noisy telemetry. Each probe below is read-only.

    let commands = read_worktree_commands(&main_root)?; // corrupt config -> Node
    // D7/D8 (docs/history/test-doctrine/CONTEXT.md, td-3): merge no longer
    // spawns `commands.test` itself — the tests door reads whether every
    // capped cell for the merging feature already carries a recorded D8
    // proof line instead (`merge_stage`'s own zero-mutation precondition,
    // verbs/cells/proof.rs `feature_proof_check`, the same helper `bee
    // close`'s tests door reads, td-2). `commands` is still read here only
    // for the companion-teardown command below.
    // worktree-companion-hook: resolved unconditionally (cheap) — there is no
    // `--with-companion` on the merge side, because the worktree's own marker
    // IS the signal. A worktree WITH a marker is torn down even when this
    // invocation opted in to nothing; there is nothing to opt in to.
    let companion_end_command = commands.companion_end.clone();

    // readGrants is consulted twice (P1's grant check, P3's fence); an
    // unparseable registry delegates here rather than from inside a hold.
    read_grants_strict(&main_root.join(".bee"))?;

    let main_root_s = p(&main_root);
    let ctrl_root_s = crate::verbs::reservations::control_root_for(&main_root_s).ok()?;
    let ctrl_root = PathBuf::from(&ctrl_root_s);
    let session_id = crate::verbs::reservations::resolve_session_id(None, &ctrl_root_s)
        .ok()?
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| WORKTREE_MERGE_SESSIONLESS_ID.to_string());

    // listQueueRecords reads each record with fsutil's WARNING readJson.
    if !crate::integration_queue::preflight_queue_readable(&ctrl_root) {
        return None;
    }
    // performCleanup's releaseAllForHolder reads the holds ledger the same
    // way. wkm-1 (D1): cleanup is now the OPT-IN outcome — `--cleanup` or an
    // explicit `worktree_cleanup_on_merge: true` are the only ways this
    // branch fires — so a corrupt ledger degrading gracefully still matters
    // on every merge that does opt in. `release_all_for_holder` itself
    // already treats an unparseable ledger as empty (best-effort), so this
    // probe matches that: it reads the bytes but never turns a parse
    // failure into a refusal.
    if cleanup {
        let ledger = main_root
            .join(".bee")
            .join("runtime")
            .join("cross-worktree-holds.json");
        if let Ok(bytes) = std::fs::read(&ledger) {
            let _ = serde_json::from_slice::<Value>(&bytes);
        }
    }

    // ── the drain (multisession-native-22 D8 stage 5) ─────────────────────
    let mut thrown: Option<String> = None;
    let drained = crate::integration_queue::run_through_queue(
        &ctrl_root,
        &id,
        &session_id,
        "main",
        queue_wait_bound_ms,
        crate::integration_queue::DEFAULT_POLL_INTERVAL_MS,
        crate::integration_queue::DEFAULT_PROCESSOR_TTL_SECONDS,
        crate::integration_queue::DEFAULT_RENEW_INTERVAL_MS,
        |hooks| {
            match merge_feature_worktree(
                &main_root,
                &id,
                cleanup,
                companion_end_command.as_deref(),
                skip_uat_flag,
                allow_unlanded.as_deref(),
                Some(hooks),
            ) {
                Ok(answer) => {
                    let ok = answer.ok;
                    Ok((Some(answer), ok))
                }
                // processAsOwner persists `error.message` into the queue
                // record and rethrows — both are deterministic here.
                Err(MErr::Thrown(message)) => Err(message),
                // The one late-delegation residual. Reachable ONLY if the
                // grants registry stops parsing BETWEEN the probe above and
                // P1's own read — a race, never an ordinary shape. Zero
                // mutations have happened to the repo, so the Node re-run
                // reproduces the same answer; the cost is one extra queue
                // record (this one, driven to 'done') plus its contention
                // rows, the same "idempotent steps, one duplicated
                // bookkeeping artifact" residual verbs/workspace_store.rs
                // and `worktree register` already document.
                Err(MErr::Ex) => Ok((None, true)),
            }
        },
    );

    let (result, ok, message_lines) = match drained {
        Err(crate::integration_queue::QErr::Msg(m))
        | Err(crate::integration_queue::QErr::LockBusy(m)) => {
            thrown = Some(m);
            (Map::new(), false, Vec::new())
        }
        Err(crate::integration_queue::QErr::Ex) => return None,
        Ok(crate::integration_queue::Drain::TimedOut(timeout)) => {
            // Advisor condition B: this text must UNAMBIGUOUSLY say the merge
            // did NOT run — never readable as success.
            let lines = vec![format!(
                "Merge of worktree {id} did NOT run: {}",
                timeout.message
            )];
            let map = match timeout.result {
                Value::Object(m) => m,
                _ => Map::new(),
            };
            (map, false, lines)
        }
        Ok(crate::integration_queue::Drain::Ran(None)) => return None, // MErr::Ex
        Ok(crate::integration_queue::Drain::Ran(Some(answer))) => {
            let lines = merge_text_lines(&id, &main_root, &answer);
            if answer.ok
                && answer.result.get("code").and_then(Value::as_str) != Some("ALREADY_UP_TO_DATE")
                && session_id != WORKTREE_MERGE_SESSIONLESS_ID
                && let Some(feature) = answer
                    .result
                    .get("branch")
                    .and_then(Value::as_str)
                    .and_then(|b| b.strip_prefix("wt/"))
            {
                crate::integration_queue::record_merger(&ctrl_root, &session_id, feature);
            }
            (answer.result, answer.ok, lines)
        }
    };
    if let Some(message) = thrown {
        return Some(ctx.fail(&message));
    }
    Some(ctx.emit_code(
        &Value::Object(result),
        &message_lines.join("\n"),
        if ok { 0 } else { 1 },
    ))
}

/// bee.mjs handleWorktreeMerge's text block, for every non-timeout outcome.
pub(crate) fn merge_text_lines(id: &str, main_root: &Path, answer: &MergeAnswer) -> Vec<String> {
    let r = &answer.result;
    let s = |key: &str| -> String { r.get(key).map(jsjson::js_to_string).unwrap_or_default() };
    let mut lines: Vec<String> = Vec::new();
    let code = r.get("code").and_then(Value::as_str).unwrap_or("");
    if answer.ok {
        if code == "ALREADY_UP_TO_DATE" {
            lines.push(format!(
                "Worktree {id} (branch {}) is already up to date with {} — nothing to merge; no commit was made.",
                s("branch"),
                p(main_root)
            ));
        } else {
            lines.push(format!(
                "Merged worktree {id} (branch {}) into {}.",
                s("branch"),
                p(main_root)
            ));
            lines.push(format!("  verify: {}", s("verify")));
            if let Some(line) = r.get("knowledge").and_then(merge_knowledge_line) {
                lines.push(line);
            }
        }
        // The companion block, shared by BOTH ok outcomes (issues-46-53 D3).
        if let Some(companion) = r.get("companion").filter(|v| js_truthy(v)) {
            lines.push(match companion.get("warning").filter(|w| js_truthy(w)) {
                Some(warning) => {
                    format!("  companion: WARNING — {}", jsjson::js_to_string(warning))
                }
                None => {
                    let session = match companion.get("sessionId").filter(|v| js_truthy(v)) {
                        Some(v) => format!(" (session {})", jsjson::js_to_string(v)),
                        None => String::new(),
                    };
                    format!("  companion: ended{session}.")
                }
            });
        }
        // D4 (proof-strength-and-expiry): the `proof-stale` advisory, on the
        // line after the `verify` field it qualifies. It names an age, not a
        // fault — the merge above it already landed (phases.rs writes this
        // key only on a merge that committed).
        if let Some(stale) = r.get("proof_stale") {
            lines.push(format!(
                "  proof-stale: {}",
                stale.get("message").map(jsjson::js_to_string).unwrap_or_default()
            ));
        }
        if let Some(carried) = r.get("proof_carried") {
            lines.push(format!(
                "  proof-carried: {}",
                carried.get("message").map(jsjson::js_to_string).unwrap_or_default()
            ));
        }
        if let Some(warning) = r.get("warning") {
            lines.push(format!(
                "  WARNING ({}): {}",
                warning.get("code").map(jsjson::js_to_string).unwrap_or_default(),
                warning.get("message").map(jsjson::js_to_string).unwrap_or_default()
            ));
        }
        if let Some(cleanup) = r.get("cleanup") {
            lines.push(if cleanup.get("ok") == Some(&Value::Bool(true)) {
                "  cleanup: worktree removed, branch deleted.".to_string()
            } else {
                format!(
                    "  cleanup: refused ({}) — {}",
                    cleanup.get("code").map(jsjson::js_to_string).unwrap_or_default(),
                    cleanup.get("reason").map(jsjson::js_to_string).unwrap_or_default()
                )
            });
            if let Some(w) = cleanup.get("warning") {
                lines.push(format!("  WARNING: {}", jsjson::js_to_string(w)));
            }
            if let Some(left) = cleanup.get("left_build_folders") {
                lines.push(format!("  {}", left_line(left)));
            }
        } else if let Some(cmd) = r.get("cleanup_suggested_command") {
            lines.push(format!(
                "  cleanup: run `{}` when ready.",
                jsjson::js_to_string(cmd)
            ));
        }
        // staging-lane D0a (trigger 3): the one nudge line, present only
        // when a staging record exists (phases.rs's merge_finish is the
        // sole writer of this key).
        if let Some(cmd) = r.get("staging_rebuild_suggested") {
            lines.push(format!(
                "  staging: main moved — run `{}` to catch staging up.",
                jsjson::js_to_string(cmd)
            ));
        }
        // mcl-2 (R1): names the close road beside the existing
        // cleanup/staging lines — the same `next_action` `merge_finish`
        // (phases.rs) just wrote onto the merged feature's lane.
        if let Some(next_action) = r.get("next_action").filter(|v| js_truthy(v)) {
            lines.push(format!("  next: {}", jsjson::js_to_string(next_action)));
        }
        if let Some(warning) = r.get("lane_close_warning").filter(|v| js_truthy(v)) {
            lines.push(format!("  WARNING: {}", jsjson::js_to_string(warning)));
        }
    } else {
        // The only non-ok arm `phases.rs` produces via `StageOut::Done` is
        // `MERGE_CONFLICT` (a real textual conflict from `git merge`);
        // `WORKTREE_MERGE_PROOF_DEBT` and every other refusal go through
        // `refuse_merge` -> `MErr::Thrown`, caught before this function ever
        // runs (see the `thrown` branch above merge_text_lines's call site),
        // so a `code`-keyed match here would never see them.
        lines.push(format!(
            "Merge of worktree {id} hit a textual conflict — the merge was aborted and {} was left byte-untouched; bee does not auto-resolve a textual conflict. Resolve it in the worktree and retry.",
            p(main_root)
        ));
    }
    lines
}

// ─── routing ──────────────────────────────────────────────────────────────

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "worktree" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    let toks: Vec<&str> = args[2..]
        .iter()
        .map(|a| a.to_str())
        .collect::<Option<Vec<_>>>()?;
    if toks.contains(&"--help") {
        return None; // Node renders command-scoped help
    }
    let (flags, use_json) = if verb == "merge" {
        parse_merge_flags(&toks)?
    } else {
        parse_flags(&toks)?
    };
    match verb {
        "list" => run_list(flags, use_json, t0),
        "register" => run_register(flags, use_json, t0),
        "unregister" => run_unregister(flags, use_json, t0),
        "new" => run_new(flags, use_json, t0),
        "enter" => run_enter(flags, use_json, t0),
        "exit" => run_exit(flags, use_json, t0),
        "merge" => run_merge(flags, use_json, t0),
        "prune" => run_prune(flags, use_json, t0),
        "caches" => run_caches(flags, use_json, t0),
        _ => None,
    }
}
