use super::*;
use crate::verbs::reservations::{js_trim, keys_known, FlagV, Flags};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

pub(crate) const KNOWLEDGE_RULES: [&str; 7] = [
    "Anchor every entry to the code files it describes in bee.anchors — files, never directories.",
    "Never restate what the code or a test shows: keep the why, the boundary, and the rejected option with how it failed; drop the how.",
    "Extend the concept that owns the subject; find it with bee knowledge search --text and bee knowledge list --area, and never file a near-duplicate beside it.",
    "Open the body with one line Read when: <the situation the reader is in>, and put the words a reader will search for — the error text, the symptom, the mechanism — in the title and description.",
    "Split a concept that passes 300 lines along its lifecycles.",
    "State the condition under which a claim holds, and mark a guess as a guess, never as a fact.",
    "For a detail that changes often (a column name, a path, a count), record how to find it, never the detail itself.",
];

pub(crate) fn delivery_rel(feature: &str) -> String {
    format!("docs/history/{feature}/delivery.md")
}

pub(crate) fn feature_knowledge_files(store_root: &Path, feature: &str) -> Vec<String> {
    let mut files = BTreeSet::new();
    for cell in read_capped_cell_traces(store_root, feature).unwrap_or_default() {
        for file in &cell.files_changed {
            let path = file.trim_start_matches("./");
            if path.starts_with("docs/knowledge/") {
                files.insert(path.to_string());
            }
        }
    }
    files.into_iter().collect()
}

pub(crate) fn build_consolidation(store_root: &Path, docs_root: &Path, feature: &str) -> Result<Value, String> {
    let proposal = match bundle_dir(docs_root) {
        None => json!({"area_updates": [], "pattern_candidates": [], "cells": []}),
        Some(dir) => match build_promotion_split(store_root, docs_root, &dir, feature) {
            None => json!({"area_updates": [], "pattern_candidates": [], "cells": []}),
            Some(Promo::Thrown(msg)) => {
                return Err(msg.replace("knowledge promote:", "knowledge consolidate:"));
            }
            Some(Promo::Ok(p)) => p,
        },
    };
    let delivery = delivery_rel(feature);
    let exists = docs_root.join(&delivery).is_file();
    Ok(json!({
        "feature": feature,
        "proposal": proposal,
        "knowledge_files": feature_knowledge_files(store_root, feature),
        "delivery": {"path": delivery, "exists": exists},
        "rules": KNOWLEDGE_RULES,
        "writes": [],
    }))
}

pub(crate) fn consolidation_text(value: &Value) -> String {
    let feature = value["feature"].as_str().unwrap_or_default();
    let mut lines = vec![format!("Consolidation brief for \"{feature}\" (writes nothing)."), String::new()];
    lines.push("Knowledge files the feature's cells changed:".to_string());
    match value["knowledge_files"].as_array() {
        Some(files) if !files.is_empty() => {
            for file in files {
                lines.push(format!("- {}", file.as_str().unwrap_or_default()));
            }
        }
        _ => lines.push("- none".to_string()),
    }
    lines.push(String::new());
    let delivery = &value["delivery"];
    lines.push(format!(
        "Delivery record: {} ({})",
        delivery["path"].as_str().unwrap_or_default(),
        if delivery["exists"].as_bool() == Some(true) { "exists" } else { "to write" }
    ));
    lines.push(String::new());
    lines.push("Knowledge rules:".to_string());
    for rule in KNOWLEDGE_RULES {
        lines.push(format!("- {rule}"));
    }
    lines.push(String::new());
    lines.push(promote_text(&value["proposal"]));
    lines.join("\n")
}

pub(crate) fn run_consolidate(flags: Flags, json: bool, pre_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["feature"]) {
        return None;
    }
    let feature = match flags.get("feature") {
        Some(FlagV::S(s)) if !js_trim(s).is_empty() => js_trim(s).to_string(),
        _ => return None,
    };
    let ctx = match g_prelude("knowledge consolidate", json, pre_json, t0)? {
        GPre::Go(c) => c,
        GPre::Emitted(code) => return Some(code),
    };
    let store_root = control_root_of(&ctx.root);
    match build_consolidation(&store_root, &ctx.root, &feature) {
        Err(msg) => Some(ctx.fail(&msg)),
        Ok(value) => {
            let text = consolidation_text(&value);
            Some(ctx.emit(&value, &text, 0))
        }
    }
}
