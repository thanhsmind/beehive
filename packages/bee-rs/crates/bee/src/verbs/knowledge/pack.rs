#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::registry::check_manifest_drift;
use crate::roots::{resolve_roots_core, resolve_store_root_any as resolve_store_root, Resolution, Roots};
use crate::state::read_config_raw;
use crate::verbs::drivers::{
    append_pack_record, docs_root_for_feature, feature_arm, learned_context_lines, pack_line_path,
    split_pack_lines, Delegate,
};

type D<T> = Result<T, Delegate>;
use crate::verbs::{emit_no_root_error, emit_unsupported_root};
use crate::verbs::reservations::{js_trim, keys_known, parse_flags, FlagV, Flags};
use serde_json::{json, Map, Number, Value};
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const PACK_STAGES: [&str; 2] = ["shaping", "planning"];

pub(crate) const PACK_DEFAULT_LANE: &str = "standard";

pub(crate) const HOLDOUT_NOTE: &str =
    "holdout: this feature loads no pack (measurement arm, knowledge_holdout_percent)";

pub(crate) fn control_root_of(root: &Path) -> PathBuf {
    match resolve_roots_core(root) {
        Resolution::LinkedValid { main_root, .. } => main_root,
        Resolution::Ordinary { work_root, .. } => work_root,
        _ => root.to_path_buf(),
    }
}

struct PackLine {
    path: String,
    title: Option<String>,
}

fn pack_lines_of(lines: &[String]) -> Vec<PackLine> {
    lines
        .iter()
        .map(|line| match line.split_once(" — ") {
            Some((_, title)) => PackLine {
                path: pack_line_path(line),
                title: (!title.is_empty()).then(|| title.to_string()),
            },
            None => PackLine { path: pack_line_path(line), title: None },
        })
        .collect()
}

fn code_lines_of(lines: &[String]) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|line| match line.split_once(" — anchored by ") {
            Some((path, concept)) => (pack_line_path(path), js_trim(concept).to_string()),
            None => (pack_line_path(line), String::new()),
        })
        .collect()
}

fn grades_for(dir: &Path, listed: &[PackLine]) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    let Some(concepts) = collect_concepts(dir) else { return out };
    let shown: Vec<&Concept> = concepts
        .iter()
        .filter(|c| listed.iter().any(|l| l.path == format!("docs/knowledge/{}", c.path)))
        .filter(|c| !string_anchors(&bee_of(&c.data)).is_empty())
        .collect();
    let Some(checkout) = checkout_of(dir) else { return out };
    for (rel, grade) in grade_area_concepts(checkout, &shown) {
        out.insert(format!("docs/knowledge/{rel}"), grade.grade);
    }
    out
}

fn string_anchors(bee: &Map<String, Value>) -> Vec<String> {
    match bee.get("anchors") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|s| js_trim(s).to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) struct PackAnswer {
    pub(crate) value: Value,
    pub(crate) lines: Vec<String>,
    pub(crate) control_root: PathBuf,
}

pub(crate) fn build_pack(
    root: &Path,
    feature: &str,
    stage: &str,
    lane: &str,
) -> D<PackAnswer> {
    let control_root = control_root_of(root);
    let checkout = docs_root_for_feature(root, feature);
    let bundle = bundle_root(root, Some(feature));
    let arm = feature_arm(&control_root, feature);

    let (knowledge_lines, code_lines) = if arm == "holdout" {
        (Vec::new(), Vec::new())
    } else {
        let cell = json!({ "id": feature, "feature": feature, "lane": lane });
        split_pack_lines(&learned_context_lines(&checkout, &cell)?)
    };

    let listed = pack_lines_of(&knowledge_lines);
    let graded = grades_for(&bundle, &listed);
    let grade_of = |path: &str| -> Option<&'static str> { graded.get(path).copied() };
    let codes = code_lines_of(&code_lines);

    let knowledge: Vec<Value> = listed
        .iter()
        .map(|item| {
            json!({
                "path": item.path,
                "title": item.title,
                "grade": grade_of(&item.path),
            })
        })
        .collect();
    let code: Vec<Value> = codes
        .iter()
        .map(|(path, by)| json!({ "path": path, "anchored_by": by }))
        .collect();

    let mut lines: Vec<String> = Vec::new();
    if arm == "holdout" {
        lines.push(HOLDOUT_NOTE.to_string());
    } else {
        for item in &listed {
            lines.push(match grade_of(&item.path) {
                Some(grade) => format!("{} [{grade}]", render_knowledge(item)),
                None => render_knowledge(item),
            });
        }
        lines.extend(code_lines.iter().cloned());
    }

    let value = json!({
        "feature": feature,
        "stage": stage,
        "knowledge_arm": arm,
        "knowledge": knowledge,
        "code": code,
        "writes": [".bee/logs/dispatch.jsonl"],
    });
    Ok(PackAnswer { value, lines, control_root })
}

fn record_row(answer: &PackAnswer, feature: &str, stage: &str) -> Map<String, Value> {
    let list = |key: &str, field: &str| {
        Value::Array(
            answer.value[key]
                .as_array()
                .map(|rows| {
                    rows.iter().filter_map(|r| r[field].as_str().map(|s| Value::String(s.to_string()))).collect()
                })
                .unwrap_or_default(),
        )
    };
    let mut record = Map::new();
    record.insert("feature".into(), Value::String(feature.to_string()));
    record.insert("stage".into(), Value::String(stage.to_string()));
    record.insert("knowledge_arm".into(), answer.value["knowledge_arm"].clone());
    record.insert("learned_context".into(), list("knowledge", "path"));
    record.insert("pack_code".into(), list("code", "path"));
    record
}

fn render_knowledge(item: &PackLine) -> String {
    match &item.title {
        Some(title) => format!("- {} — {title}", item.path),
        None => format!("- {}", item.path),
    }
}

pub(crate) fn run_pack(flags: Flags, json: bool, pre_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["feature", "stage", "lane"]) {
        return None;
    }
    let feature = match flags.get("feature") {
        Some(FlagV::S(s)) if !js_trim(s).is_empty() => js_trim(s).to_string(),
        _ => return None,
    };
    let stage = match flags.get("stage") {
        Some(FlagV::S(s)) if !js_trim(s).is_empty() => js_trim(s).to_string(),
        _ => return None,
    };
    let lane = match flags.get("lane") {
        None => PACK_DEFAULT_LANE.to_string(),
        Some(FlagV::S(s)) if !js_trim(s).is_empty() => js_trim(s).to_string(),
        _ => return None,
    };
    lane_budget(&lane)?;

    let ctx = match g_prelude("knowledge pack", json, pre_json, t0)? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    if !PACK_STAGES.contains(&stage.as_str()) {
        return Some(ctx.fail(&format!(
            "knowledge pack: bad_stage — --stage must be one of {}, got {stage:?}.",
            PACK_STAGES.join("|")
        )));
    }
    let answer = build_pack(&ctx.root, &feature, &stage, &lane).ok()?;
    if !crate::verbs::feedback::value_js_safe(&answer.value) {
        return None;
    }
    append_pack_record(&answer.control_root, &record_row(&answer, &feature, &stage));
    Some(ctx.emit(&answer.value, &answer.lines.join("\n"), 0))
}
