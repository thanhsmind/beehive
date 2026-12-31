use crate::jsjson;
use crate::session_identity::locate_caller;
use crate::verbs::record_timing;
use crate::verbs::reservations::{keys_known, parse_flags, Flags};
use crate::verbs::state_group::{
    acquire_state_lock, ensure_workflow_record_for_feature, start_lane, validate_route_set_flags,
};
use crate::verbs::status_full::find_granted_worktree_for_feature;
use crate::verbs::workflow_store::{
    acquire_named_lock, find_live_workflow, lane_lock_name, list_lanes, list_workflows,
    read_lane_strict, rebuild_lane_projection, update_workflow_assuming_lock, wf_id, write_lane,
};
use crate::verbs::worktree::{
    build_instruction, build_session_transition, check_shared_nested_checkout_guard,
    create_feature_worktree, emit_pi_transition_marker_if_present, feature_slug_ok, p, prelude,
    CErr, CompanionSpec, Pre,
};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const DEFAULT_WIP_LIMIT: usize = 5;

const WIP_OPEN_PHASES: &[&str] = &[
    "exploring",
    "planning",
    "swarming",
    "compounding",
    "scribing",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct WipWarning {
    count: usize,
    limit: usize,
    oldest: Vec<String>,
}

fn wip_limit_from_config(config: &Map<String, Value>) -> usize {
    match config.get("wip_limit") {
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|v| usize::try_from(v).ok())
            .unwrap_or(DEFAULT_WIP_LIMIT),
        _ => DEFAULT_WIP_LIMIT,
    }
}

fn evaluate_wip_warning(
    lanes: &[Map<String, Value>],
    started_feature: &str,
    config: &Map<String, Value>,
) -> Option<WipWarning> {
    let limit = wip_limit_from_config(config);
    if limit == 0 {
        return None;
    }

    let mut open: Vec<(&str, Option<&str>)> = Vec::new();
    let mut seen = HashSet::new();
    for lane in lanes {
        let Some(feature) = lane.get("feature").and_then(Value::as_str) else {
            continue;
        };
        if feature == started_feature || !seen.insert(feature) {
            continue;
        }
        let Some(phase) = lane.get("phase").and_then(Value::as_str) else {
            continue;
        };
        if !WIP_OPEN_PHASES.contains(&phase) {
            continue;
        }
        if matches!(lane.get("status").and_then(Value::as_str), Some("closed")) {
            continue;
        }
        let created_at = lane.get("created_at").and_then(Value::as_str);
        open.push((feature, created_at));
    }

    let count = open.len();
    if count < limit {
        return None;
    }

    open.sort_by(|(feat_a, ts_a), (feat_b, ts_b)| {
        (ts_a.is_none(), ts_a.unwrap_or(""), *feat_a)
            .cmp(&(ts_b.is_none(), ts_b.unwrap_or(""), *feat_b))
    });

    let oldest = open
        .into_iter()
        .take(3)
        .map(|(feat, _)| feat.to_string())
        .collect();

    Some(WipWarning {
        count,
        limit,
        oldest,
    })
}

pub fn try_native(args: &[OsString], t0: Instant) -> Option<ExitCode> {
    if args.first()?.to_str()? != "feature" {
        return None;
    }
    let verb = args.get(1)?.to_str()?;
    match verb {
        "start" => run_start(&args[2..], t0),
        "finish" => run_finish(&args[2..], t0),
        _ => None,
    }
}

fn run_start(tokens: &[OsString], t0: Instant) -> Option<ExitCode> {
    let strs: Vec<&str> = tokens.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    let (flags, use_json) = parse_flags(&strs)?;
    if !keys_known(
        &flags,
        &[
            "feature",
            "class",
            "lane",
            "flags",
            "files",
        ],
    ) {
        return None;
    }

    let feature = match flags.req_str("feature") {
        Some(f) => f.to_string(),
        None => {
            let msg = "bee feature start: missing required flag: --feature";
            if use_json {
                println!("{}", jsjson::stringify(&json!({"error": msg})));
            } else {
                eprintln!("{msg}");
            }
            return Some(ExitCode::FAILURE);
        }
    };

    if !feature_slug_ok(&feature) {
        let msg = format!(
            "[WORKTREE_INVALID_SLUG] feature slug {} must match /^[a-z0-9][a-z0-9-]*$/ (lowercase letters/digits, starting with a letter or digit, hyphens allowed after that).",
            jsjson::stringify(&Value::String(feature))
        );
        if use_json {
            println!("{}", jsjson::stringify(&json!({"error": msg})));
        } else {
            eprintln!("{msg}");
        }
        return Some(ExitCode::FAILURE);
    }

    let mut route_flags = Flags(Vec::new());
    if let Some(v) = flags.get("class") {
        route_flags.insert("class", v.clone());
    }
    if let Some(v) = flags.get("lane") {
        route_flags.insert("lane", v.clone());
    }
    if let Some(v) = flags.get("files") {
        route_flags.insert("files", v.clone());
    }
    if let Some(v) = flags.get("flags") {
        route_flags.insert("flags", v.clone());
    }

    let mut route_object = match validate_route_set_flags(&route_flags) {
        Ok(Ok(obj)) => obj,
        Ok(Err(msg)) => {
            if use_json {
                println!("{}", jsjson::stringify(&json!({"error": msg})));
            } else {
                eprintln!("{msg}");
            }
            return Some(ExitCode::FAILURE);
        }
        Err(_) => return None,
    };


    let ctx = match prelude("feature start", use_json, t0)? {
        Pre::Go(c) => *c,
        Pre::Emitted(code) => return Some(code),
    };
    if ctx.kind != "ordinary" {
        return Some(ctx.fail(&format!(
            "\"bee feature start\" must be run from inside the main checkout, not a \"{}\" checkout — run it from the main repo root, then open your next session inside the created worktree.",
            ctx.kind
        )));
    }
    let main_root = ctx.work_root.clone();

    let main_root_s = p(&main_root);
    let mut waiver: Option<String> = None;
    if let Ok(ctrl_root) = crate::verbs::reservations::control_root_for(&main_root_s) {
        let session_id = crate::verbs::reservations::resolve_session_id(None, &ctrl_root).ok().flatten();
        if let Some(sid) = session_id.as_deref()
            && let Some(merged) = crate::integration_queue::merged_feature_of(Path::new(&ctrl_root), sid)
            && merged != feature
        {
            waiver = Some("own-project session".to_string());
        }
        if let Err(msg) = check_shared_nested_checkout_guard(
            &main_root,
            &ctrl_root,
            session_id.as_deref(),
            &feature,
        ) {
            return Some(ctx.fail(&msg));
        }
    }

    let mut lock_busy: Option<String> = None;
    let created = match create_feature_worktree(
        &main_root,
        &feature,
        None,
        CompanionSpec::default(),
        &mut lock_busy,
    ) {
        Ok(c) => c,
        Err(CErr::Refuse(msg)) => return Some(ctx.fail(&msg)),
        Err(CErr::Ex) => {
            let msg = lock_busy?;
            return Some(ctx.fail(&msg))
        },
    };

    let caller = locate_caller();
    let instruction = build_instruction(
        caller.as_ref(),
        "enter-worktree",
        &p(&created.worktree_root),
        Some(&created.id),
    );
    if let Ok(transition) = build_session_transition(
        "enter-worktree",
        &main_root,
        &created.worktree_root,
        &created.id,
        Some(&feature),
        None,
    ) {
        emit_pi_transition_marker_if_present(&transition);
    }

    let workflows = match list_workflows(&main_root) {
        Ok(w) => w,
        Err(_) => return None,
    };
    let guard = match acquire_state_lock(&main_root) {
        Ok(g) => g,
        Err(_) => return None,
    };
    let legacy = start_lane(
        &main_root,
        &main_root,
        &feature,
        None,
        "exploring",
        None,
        &[],
        &workflows,
    );
    drop(guard);
    let legacy = match legacy {
        Ok(Ok(rec)) => rec,
        Ok(Err(refusal)) => return Some(ctx.fail(&refusal)),
        Err(_) => return None,
    };

    if ensure_workflow_record_for_feature(
        &main_root,
        &feature,
        "exploring",
        None,
        legacy.get("summary"),
        legacy.get("next_action"),
        None,
    )
    .is_err()
    {
        return None;
    }

    let lock_name = lane_lock_name(&feature);
    if let Ok(guard) = acquire_named_lock(&main_root, &lock_name) {
        let _ = rebuild_lane_projection(&main_root, &feature);
        drop(guard);
    }

    let mut lane_map = match read_lane_strict(&main_root, &feature) {
        Ok(Some(m)) => m,
        _ => return None,
    };
    route_object.insert("feature".into(), json!(feature));
    lane_map.insert("route".into(), Value::Object(route_object.clone()));
    if write_lane(&main_root, &lane_map).is_err() {
        return None;
    }

    if let Some(reason) = waiver.as_deref()
        && let Err(e) = crate::audit::append(&main_root, "handoff-waived", &feature, None, reason, "feature start", None)
    {
        eprintln!("warning: could not write the handoff-waived audit row: {e}");
    }

    if let Ok(live) = list_workflows(&main_root)
        && let Some(wf) = find_live_workflow(&live, &feature) {
            let mut patch = Map::new();
            patch.insert("route".into(), Value::Object(route_object.clone()));
            let _ = update_workflow_assuming_lock(&main_root, &wf_id(wf), patch);
        }

    let config = crate::state::read_config_raw(&main_root);
    let lanes = list_lanes(&main_root).unwrap_or_default();
    let wip_warning = evaluate_wip_warning(&lanes, &feature, &config);

    if use_json {
        let mut out = json!({
            "worktree": p(&created.worktree_root),
            "instruction": instruction,
        });
        if let Some(ref w) = wip_warning
            && let Some(obj) = out.as_object_mut()
        {
            obj.insert(
                "wip_warning".into(),
                json!({
                    "count": w.count,
                    "limit": w.limit,
                    "oldest": w.oldest,
                }),
            );
        }
        println!("{}", jsjson::stringify(&out));
    } else {
        if let Some(ref w) = wip_warning {
            eprintln!(
                "warning: {} open features (wip_limit {}); oldest: {}",
                w.count,
                w.limit,
                w.oldest.join(", ")
            );
        }
        println!("{}", p(&created.worktree_root));
        println!("{instruction}");
    }
    record_timing(&main_root, "feature start", t0, true);
    crate::herding::paseo::rename_leader(&main_root, &feature);
    Some(ExitCode::SUCCESS)
}

fn run_finish(tokens: &[OsString], t0: Instant) -> Option<ExitCode> {
    let strs: Vec<&str> = tokens.iter().map(|a| a.to_str()).collect::<Option<Vec<_>>>()?;
    let (flags, use_json) = parse_flags(&strs)?;
    if !keys_known(&flags, &["feature", "areas"]) {
        return None;
    }

    let feature = match flags.req_str("feature") {
        Some(f) => f.to_string(),
        None => {
            let msg = "bee feature finish: missing required flag: --feature";
            if use_json {
                println!("{}", jsjson::stringify(&json!({"error": msg})));
            } else {
                eprintln!("{msg}");
            }
            return Some(ExitCode::FAILURE);
        }
    };
    let areas = match flags.req_str("areas") {
        Some(a) => a.to_string(),
        None => {
            let msg = "bee feature finish: missing required flag: --areas";
            if use_json {
                println!("{}", jsjson::stringify(&json!({"error": msg})));
            } else {
                eprintln!("{msg}");
            }
            return Some(ExitCode::FAILURE);
        }
    };

    let ctx = match prelude("feature finish", use_json, t0)? {
        Pre::Go(c) => *c,
        Pre::Emitted(code) => return Some(code),
    };
    if ctx.kind != "ordinary" {
        return Some(ctx.fail(&format!(
            "\"bee feature finish\" must be run from inside the main checkout, not a \"{}\" checkout — nothing was merged; run it from the main repo root.",
            ctx.kind
        )));
    }
    let main_root = ctx.work_root.clone();

    let worktree_id = find_granted_worktree_for_feature(&main_root, &feature);
    let id = match worktree_id {
        Some((id, _)) => id,
        None => {
            let repo_basename = main_root
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("repo");
            format!("{repo_basename}--wt--{feature}")
        }
    };

    let mut merge_argv = vec![
        OsString::from("worktree"),
        OsString::from("merge"),
        OsString::from("--id"),
        OsString::from(id),
    ];
    if use_json {
        merge_argv.push(OsString::from("--json"));
    }
    let code = match crate::verbs::worktree::try_native(&merge_argv, Instant::now()) {
        Some(c) => c,
        None => ExitCode::FAILURE,
    };
    if code != ExitCode::SUCCESS {
        record_timing(&main_root, "feature finish", t0, false);
        return Some(code);
    }

    let lane_path = main_root.join(".bee").join("lanes").join(format!("{feature}.json"));
    if lane_path.exists()
        && let Ok(content) = std::fs::read_to_string(&lane_path)
            && let Ok(val) = serde_json::from_str::<Value>(&content)
                && let Some(old_phase) = val.get("phase").and_then(|p| p.as_str())
                    && (old_phase == "exploring" || old_phase == "planning") {
                        let mut set_argv = vec![
                            OsString::from("state"),
                            OsString::from("set"),
                            OsString::from("--lane"),
                            OsString::from(&feature),
                            OsString::from("--owner"),
                            OsString::from(old_phase),
                            OsString::from("--phase"),
                            OsString::from("swarming"),
                        ];
                        if use_json {
                            set_argv.push(OsString::from("--json"));
                        }
                        let code = match crate::verbs::state_group::try_native(&set_argv, Instant::now()) {
                            Some(c) => c,
                            None => ExitCode::FAILURE,
                        };
                        if code != ExitCode::SUCCESS {
                            record_timing(&main_root, "feature finish", t0, false);
                            return Some(code);
                        }
                        println!("feature finish: lane {feature} phase {old_phase} -> swarming (merge proved the cells)");
                    }

    let mut scribing_argv = vec![
        OsString::from("state"),
        OsString::from("scribing-run"),
        OsString::from("--feature"),
        OsString::from(&feature),
        OsString::from("--areas"),
        OsString::from(&areas),
        OsString::from("--next-action"),
        OsString::from("close"),
    ];
    if main_root.join(".bee").join("lanes").join(format!("{feature}.json")).exists() {
        scribing_argv.push(OsString::from("--lane"));
        scribing_argv.push(OsString::from(&feature));
    }
    if use_json {
        scribing_argv.push(OsString::from("--json"));
    }
    let code = match crate::verbs::state_group::try_native(&scribing_argv, Instant::now()) {
        Some(c) => c,
        None => ExitCode::FAILURE,
    };
    if code != ExitCode::SUCCESS {
        record_timing(&main_root, "feature finish", t0, false);
        return Some(code);
    }

    let mut close_argv = vec![
        OsString::from("close"),
        OsString::from("--feature"),
        OsString::from(&feature),
    ];
    if use_json {
        close_argv.push(OsString::from("--json"));
    }
    let code = match crate::verbs::drivers::try_native(&close_argv, Instant::now()) {
        Some(c) => c,
        None => ExitCode::FAILURE,
    };
    let ok = code == ExitCode::SUCCESS;
    record_timing(&main_root, "feature finish", t0, ok);
    Some(code)
}
