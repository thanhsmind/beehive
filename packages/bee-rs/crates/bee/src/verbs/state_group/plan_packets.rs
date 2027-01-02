// `gate preview` / `state gate --preview` — parse, validate, hash, and render
// exact cell execution packets from the feature worktree plan.md (D3).
#![allow(unused_imports)]

use super::*;
use crate::jsjson;
use crate::verbs::cells::{id_pattern_ok, skills_problem, LANES};
use crate::verbs::knowledge::{parse_frontmatter, Fm};
use crate::verbs::reservations::{
    finish, js_disp, keys_known, now_iso, parse_flags, truthy,
    Err2, Flags, Out, R2,
};
use crate::verbs::workflow_store::list_workflows;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// `## Some title` -> `(2, "Some title")`, for 1-6 hashes followed by whitespace.
fn heading_level_and_title(line: &str) -> Option<(usize, &str)> {
    let t = line.trim();
    let hashes = t.len() - t.trim_start_matches('#').len();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let rest = &t[hashes..];
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    Some((hashes, rest.trim()))
}

/// `## Some title` -> `Some title`, for 1-6 hashes followed by whitespace.
fn heading_title(line: &str) -> Option<&str> {
    heading_level_and_title(line).map(|(_, title)| title)
}

/// Find the `## Cells...` section in plan.md text.
fn find_cells_section(text: &str) -> Option<&str> {
    let mut start = None;
    let mut end = text.len();
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let here = offset;
        offset += line.len();
        if let Some(title) = heading_title(line) {
            let lower = title.to_ascii_lowercase();
            if start.is_none() {
                if lower.starts_with("cells") {
                    start = Some(offset);
                }
            } else {
                end = here;
                break;
            }
        }
    }
    let start = start?;
    Some(&text[start..end.max(start)])
}

/// Extract the first fenced JSON block (` ```json ... ``` ` or ` ``` ... ``` `) from text.
fn extract_fenced_json(section: &str) -> Option<String> {
    let mut in_fence = false;
    let mut block = String::new();
    for line in section.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if !in_fence {
                in_fence = true;
                continue;
            } else {
                return Some(block);
            }
        }
        if in_fence {
            block.push_str(line);
            block.push('\n');
        }
    }
    None
}

pub(crate) enum PlanPacketError {
    Single(String),
    Problems(Vec<String>),
}

pub(crate) fn parse_plan_packets_problems(text: &str) -> Result<Vec<Value>, PlanPacketError> {
    plan_packet_problems(text, None)
}

fn plan_packet_problems(text: &str, root: Option<&Path>) -> Result<Vec<Value>, PlanPacketError> {
    let Some(section) = find_cells_section(text) else {
        return Err(PlanPacketError::Single("plan.md has no \"## Cells...\" section".to_string()));
    };
    let Some(fenced) = extract_fenced_json(section) else {
        return Err(PlanPacketError::Single("the cells preview section carries no fenced JSON code block".to_string()));
    };
    let parsed: Value = serde_json::from_str(&fenced)
        .map_err(|e| PlanPacketError::Single(format!("could not parse cell packet JSON from plan.md: {e}")))?;
    let cells = match parsed {
        Value::Array(a) => a,
        _ => return Err(PlanPacketError::Single("cell packet must be a JSON array of cell objects".to_string())),
    };
    if cells.is_empty() {
        return Err(PlanPacketError::Single("the cell packet has zero cells \u{2014} current slice must declare at least one cell".to_string()));
    }

    let mut problems = Vec::new();
    for (idx, cell) in cells.iter().enumerate() {
        let n = idx + 1;
        let Value::Object(map) = cell else {
            problems.push(format!("cell {n} is not a JSON object"));
            continue;
        };
        let id = map.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        if id.is_empty() {
            problems.push(format!("cell {n} is missing required field \"id\""));
        } else if !id_pattern_ok(id) {
            problems.push(format!("cell {n} has invalid id \"{id}\""));
        }
        let id_disp = if id.is_empty() {
            format!("cell {n}")
        } else {
            format!("cell \"{id}\"")
        };

        for field in ["title", "action", "verify"] {
            match map.get(field).and_then(|v| v.as_str()).map(str::trim) {
                Some(s) if !s.is_empty() => {}
                _ => problems.push(format!(
                    "{id_disp} is missing required field \"{field}\" (non-empty string)"
                )),
            }
        }

        match map.get("files") {
            Some(Value::Array(a))
                if !a.is_empty()
                    && a.iter().all(|item| matches!(item, Value::String(s) if !s.trim().is_empty())) => {}
            _ => problems.push(format!(
                "{id_disp} is missing required field \"files\" (non-empty array of file path strings)"
            )),
        }

        match map.get("read_first") {
            Some(Value::Array(a)) if a.iter().all(|item| matches!(item, Value::String(_))) => {}
            _ => problems.push(format!(
                "{id_disp} is missing required field \"read_first\" (array of strings)"
            )),
        }

        if let Some(problem) = map.get("skills").and_then(skills_problem) {
            problems.push(format!("{id_disp} field \"skills\" {problem}"));
        }

        let lane = map.get("lane").and_then(|v| v.as_str()).unwrap_or("").trim();
        if lane.is_empty() || !LANES.contains(&lane) {
            problems.push(format!(
                "{id_disp} has invalid lane \"{lane}\" \u{2014} must be one of {}",
                LANES.join(", ")
            ));
        }

        let role = map.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
        if role.is_empty() {
            problems.push(format!(
                "{id_disp} is missing required field \"role\" (non-empty string)"
            ));
        }

        match map.get("must_haves") {
            Some(Value::Object(mh)) => {
                if lane == "standard" || lane == "high-risk" {
                    match mh.get("truths") {
                        Some(Value::Array(t))
                            if !t.is_empty()
                                && t.iter().all(|item| {
                                    matches!(item, Value::String(s) if !s.trim().is_empty())
                                }) => {}
                        _ => problems.push(format!(
                            "{id_disp} requires non-empty must_haves.truths for lane \"{lane}\""
                        )),
                    }
                    match mh.get("why").and_then(|v| v.as_str()).map(str::trim) {
                        Some(s) if !s.is_empty() => {}
                        _ => problems.push(format!(
                            "{id_disp} requires non-empty must_haves.why for lane \"{lane}\""
                        )),
                    }
                    match mh.get("out_of_scope") {
                        Some(Value::Array(a))
                            if a.iter().all(|item| matches!(item, Value::String(_))) => {}
                        _ => problems.push(format!(
                            "{id_disp} requires must_haves.out_of_scope (array of strings) for lane \"{lane}\""
                        )),
                    }
                }
            }
            _ => problems.push(format!(
                "{id_disp} is missing required object field \"must_haves\""
            )),
        }
    }

    let high_risk = cells.iter().any(|cell| {
        let lane = cell.get("lane").and_then(Value::as_str).unwrap_or("").trim();
        lane == "high-risk" || !LANES.contains(&lane)
    });
    let no_test_command = root.is_some_and(|root| crate::verbs::test_runner::declared_test_commands(root).is_none());

    for cell in &cells {
        let Some(map) = cell.as_object() else {
            continue;
        };
        let id = map.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        let role = map.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
        if id.is_empty()
            || role.is_empty()
            || role == "test"
            || crate::verbs::cells::proof::has_dependent_with_role_test(&cells, id, false)
        {
            continue;
        }
        let files: Vec<String> = map
            .get("files")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).filter(|f| crate::verbs::cells::counted_path(f)).map(str::to_string).collect())
            .unwrap_or_default();
        let feature = map.get("feature").and_then(Value::as_str).unwrap_or("");
        let hard_flag = root
            .and_then(|root| crate::verbs::cells::route_flags(root, feature))
            .is_some_and(|flags| flags.iter().any(|f| HARD_GATE_ROUTE_FLAGS.contains(&f.as_str())));
        let protected = match root {
            Some(root) => crate::verbs::cells::risky_path(root, &files),
            None => files.iter().find(|f| crate::verbs::cells::protected_path(f)).cloned(),
        };
        let known = high_risk
            || hard_flag
            || protected.is_some()
            || (no_test_command && crate::verbs::cells::proof::touches_code(cell));
        if known {
            problems.push(format!(
                "cell \"{id}\" has role \"{role}\" with no role \"test\" cell depending on it. FIX: add a role \"test\" cell with deps [\"{id}\"]"
            ));
        } else if map.get("lane").and_then(Value::as_str).map(str::trim) == Some("standard") {
            eprintln!(
                "NOTE: cell \"{id}\" is standard work with no known risk in the plan; the merge door decides on the final diff whether it needs a role \"test\" cell."
            );
        }
    }

    if !problems.is_empty() {
        return Err(PlanPacketError::Problems(problems));
    }
    Ok(cells)
}

/// Parse and validate the exact cell packet from plan.md.
pub(crate) fn parse_plan_packets(text: &str, root: Option<&Path>) -> Result<Vec<Value>, String> {
    plan_packet_problems(text, root).map_err(|err| match err {
        PlanPacketError::Single(s) => s,
        PlanPacketError::Problems(problems) => format!("cell packet validation failed: {}", problems.join("; ")),
    })
}

/// Check if the plan frontmatter specifies `artifact_contract: bee-plan/v2`.
fn is_v2_plan(text: &str) -> bool {
    match parse_frontmatter(text) {
        Fm::Parsed { data, .. } => {
            data.get("artifact_contract").and_then(Value::as_str) == Some("bee-plan/v2")
        }
        _ => false,
    }
}

/// Find all `## Role assignments` sections in plan.md text.
fn find_role_assignments_sections(text: &str) -> Vec<&str> {
    let mut sections = Vec::new();
    let mut current_start: Option<usize> = None;
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let here = offset;
        offset += line.len();
        if let Some((hashes, title)) = heading_level_and_title(line) {
            if let Some(start) = current_start {
                sections.push(&text[start..here]);
                current_start = None;
            }
            if hashes == 2 && title.eq_ignore_ascii_case("Role assignments") {
                current_start = Some(offset);
            }
        }
    }
    if let Some(start) = current_start {
        sections.push(&text[start..]);
    }
    sections
}

/// Canonical SHA-256 of sorted {role, description} rows from bee team show --runtime <runtime> --json.
pub(crate) fn compute_canonical_roster_sha256(roles_arr: &[Value]) -> (String, HashSet<String>) {
    let mut configured_roles = HashSet::new();
    let mut sorted_roles = Vec::new();
    for r in roles_arr {
        if let Some(role_name) = r.get("role").and_then(Value::as_str) {
            configured_roles.insert(role_name.to_string());
            let desc = r.get("description").cloned().unwrap_or(Value::Null);
            sorted_roles.push((role_name.to_string(), desc));
        }
    }
    sorted_roles.sort_by(|a, b| a.0.cmp(&b.0));
    let mut canonical_rows = Vec::new();
    for (role, desc) in sorted_roles {
        let mut row_map = BTreeMap::new();
        row_map.insert("description".to_string(), desc);
        row_map.insert("role".to_string(), Value::String(role));
        canonical_rows.push(row_map);
    }
    let json_bytes = serde_json::to_vec(&canonical_rows).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&json_bytes);
    let sha256_hex = format!("{:x}", hasher.finalize());
    (sha256_hex, configured_roles)
}

/// Parse and validate the exact Role-plan packet contract from plan.md.
pub(crate) fn parse_role_plan(root: &Path, text: &str) -> Result<Option<Value>, String> {
    let is_v2 = is_v2_plan(text);
    let sections = find_role_assignments_sections(text);

    if !is_v2 {
        if !sections.is_empty() {
            return Err("role_plan_requires_v2: plan carries a \"## Role assignments\" section but lacks \"artifact_contract: bee-plan/v2\" frontmatter. FIX: upgrade plan frontmatter to bee-plan/v2 or remove the role assignments section.".to_string());
        }
        return Ok(None);
    }

    if sections.is_empty() {
        return Err("role_plan_required: v2 plan requires one valid \"## Role assignments\" section with fenced JSON role_plan. FIX: add \"## Role assignments\" section to plan.md.".to_string());
    }
    if sections.len() > 1 {
        return Err("role_plan_duplicate_section: v2 plan has multiple \"## Role assignments\" sections (expected exactly one). FIX: merge duplicate role assignments sections.".to_string());
    }

    let section = sections[0];
    let Some(fenced) = extract_fenced_json(section) else {
        return Err("role_plan_malformed: \"## Role assignments\" section carries no fenced JSON code block. FIX: provide fenced JSON in ## Role assignments.".to_string());
    };

    let parsed: Value = serde_json::from_str(&fenced)
        .map_err(|e| format!("role_plan_malformed: could not parse role plan JSON: {e}"))?;

    let Value::Object(map) = &parsed else {
        return Err("role_plan_malformed: role plan must be a JSON object".to_string());
    };

    for key in map.keys() {
        if !["schema_version", "runtime", "roster_sha256", "stages"].contains(&key.as_str()) {
            return Err(format!("role_plan_unknown_field: unknown field \"{key}\" in role plan object"));
        }
    }

    match map.get("schema_version").and_then(Value::as_str) {
        Some("1.0") => {}
        _ => return Err("role_plan_malformed: role plan \"schema_version\" must be exact string \"1.0\"".to_string()),
    }

    let runtime = match map.get("runtime").and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => s,
        _ => return Err("role_plan_malformed: role plan missing required field \"runtime\" (non-empty string)".to_string()),
    };

    let table_val = crate::verbs::models_group::team_table(root, Some(runtime))
        .map_err(|e| format!("role_plan_unsupported_runtime: {e}"))?;
    let runtimes_arr = table_val.get("runtimes").and_then(Value::as_array)
        .ok_or_else(|| format!("role_plan_unsupported_runtime: no runtimes returned for \"{runtime}\""))?;
    let rt_entry = runtimes_arr.iter()
        .find(|r| r.get("runtime").and_then(Value::as_str) == Some(runtime))
        .ok_or_else(|| format!("role_plan_unsupported_runtime: runtime \"{runtime}\" not found in team table"))?;
    let roles_arr = rt_entry.get("roles").and_then(Value::as_array)
        .ok_or_else(|| format!("role_plan_unsupported_runtime: no roles found for runtime \"{runtime}\""))?;

    let (expected_roster_sha, configured_roles) = compute_canonical_roster_sha256(roles_arr);

    let plan_sha = match map.get("roster_sha256").and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => s,
        _ => return Err("role_plan_malformed: role plan missing required field \"roster_sha256\" (non-empty string)".to_string()),
    };
    if plan_sha != expected_roster_sha {
        return Err(format!(
            "role_plan_roster_stale: roster digest mismatch for runtime \"{runtime}\" (expected {expected_roster_sha}, got {plan_sha}). FIX: update plan.md roster_sha256 to {expected_roster_sha}."
        ));
    }

    let stages = match map.get("stages").and_then(Value::as_array) {
        Some(arr) if !arr.is_empty() => arr,
        _ => return Err("role_plan_malformed: role plan \"stages\" must be a non-empty array".to_string()),
    };

    let mut seen_stages = HashSet::new();
    let mut covered_roles = HashSet::new();

    for (idx, stage_val) in stages.iter().enumerate() {
        let n = idx + 1;
        let Value::Object(stage_map) = stage_val else {
            return Err(format!("role_plan_malformed: stage {n} is not a JSON object"));
        };

        let stage_name = match stage_map.get("stage").and_then(Value::as_str).map(str::trim) {
            Some(s) if !s.is_empty() => s,
            _ => return Err(format!("role_plan_missing_field: stage {n} is missing required field \"stage\" (non-empty string)")),
        };
        if !seen_stages.insert(stage_name.to_string()) {
            return Err(format!("role_plan_duplicate_stage: duplicate stage name \"{stage_name}\" in role plan"));
        }

        let classification = match stage_map.get("classification").and_then(Value::as_str).map(str::trim) {
            Some(s) if matches!(s, "required" | "conditional" | "not-applicable") => s,
            Some(s) => return Err(format!("role_plan_invalid_classification: stage \"{stage_name}\" has invalid classification \"{s}\" (must be \"required\", \"conditional\", or \"not-applicable\")")),
            None => return Err(format!("role_plan_missing_field: stage \"{stage_name}\" is missing required field \"classification\"")),
        };

        for key in stage_map.keys() {
            let is_known = match classification {
                "conditional" => ["stage", "classification", "role", "reason", "condition"].contains(&key.as_str()),
                _ => ["stage", "classification", "role", "reason"].contains(&key.as_str()),
            };
            if !is_known {
                return Err(format!("role_plan_unknown_field: stage \"{stage_name}\" has unknown field \"{key}\""));
            }
        }

        if classification == "conditional" {
            match stage_map.get("condition").and_then(Value::as_str).map(str::trim) {
                Some(s) if !s.is_empty() => {}
                _ => return Err(format!("role_plan_missing_field: conditional stage \"{stage_name}\" is missing required field \"condition\" (non-empty string)")),
            }
        }

        let role = match stage_map.get("role").and_then(Value::as_str).map(str::trim) {
            Some(s) if !s.is_empty() => s,
            _ => return Err(format!("role_plan_missing_field: stage \"{stage_name}\" is missing required field \"role\" (non-empty string)")),
        };
        if !configured_roles.contains(role) {
            return Err(format!("role_plan_unconfigured_role: stage \"{stage_name}\" references unconfigured role \"{role}\" for runtime \"{runtime}\""));
        }
        covered_roles.insert(role.to_string());

        match stage_map.get("reason").and_then(Value::as_str).map(str::trim) {
            Some(s) if !s.is_empty() => {}
            _ => return Err(format!("role_plan_missing_field: stage \"{stage_name}\" is missing required field \"reason\" (non-empty string)")),
        }
    }

    let missing_roles: Vec<_> = configured_roles
        .difference(&covered_roles)
        .cloned()
        .collect();
    if !missing_roles.is_empty() {
        let mut sorted_missing = missing_roles;
        sorted_missing.sort();
        return Err(format!(
            "role_plan_incomplete_coverage: role plan does not cover all configured roles for runtime \"{runtime}\". Missing: {}",
            sorted_missing.join(", ")
        ));
    }

    Ok(Some(parsed))
}

/// SHA-256 of plan.md bytes.
pub(crate) fn compute_plan_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Render preview text showing action, files, read_first, must_haves, exact verify, and role plan.
pub(crate) fn render_preview_text(
    feature: &str,
    cells: &[Value],
    plan_sha256: &str,
    role_plan: Option<&Value>,
) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Gate preview for feature \"{feature}\" ({} cell(s), plan sha256: {plan_sha256}):",
        cells.len()
    ));
    if let Some(rp) = role_plan {
        let runtime = rp.get("runtime").and_then(Value::as_str).unwrap_or("?");
        let roster_sha = rp.get("roster_sha256").and_then(Value::as_str).unwrap_or("?");
        lines.push(format!("\nRole plan (runtime: {runtime}, roster sha256: {roster_sha}):"));
        if let Some(stages) = rp.get("stages").and_then(Value::as_array) {
            for s in stages {
                let stage = s.get("stage").and_then(Value::as_str).unwrap_or("?");
                let classification = s.get("classification").and_then(Value::as_str).unwrap_or("?");
                let role = s.get("role").and_then(Value::as_str).unwrap_or("?");
                let reason = s.get("reason").and_then(Value::as_str).unwrap_or("");
                let mut stage_line = format!("  Stage: {stage} \u{2014} classification: {classification}, role: {role}");
                if let Some(cond) = s.get("condition").and_then(Value::as_str) {
                    stage_line.push_str(&format!(", condition: {cond}"));
                }
                stage_line.push_str(&format!(", reason: {reason}"));
                lines.push(stage_line);
            }
        }
    }
    for cell in cells {
        let id = cell.get("id").and_then(|v| v.as_str()).unwrap_or("?");
        let title = cell.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let lane = cell.get("lane").and_then(|v| v.as_str()).unwrap_or("");
        let role = cell.get("role").and_then(|v| v.as_str()).unwrap_or("");
        let action = cell.get("action").and_then(|v| v.as_str()).unwrap_or("");
        let verify = cell.get("verify").and_then(|v| v.as_str()).unwrap_or("");
        let files: Vec<&str> = cell
            .get("files")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let read_first: Vec<&str> = cell
            .get("read_first")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        let must_haves = cell.get("must_haves").cloned().unwrap_or(Value::Null);

        lines.push(format!("\nCell: {id} \u{2014} {title}"));
        lines.push(format!("  lane: {lane}, role: {role}"));
        lines.push(format!("  action: {action}"));
        lines.push(format!("  files: {}", files.join(", ")));
        if let Some(skills) = cell.get("skills").and_then(Value::as_array) {
            let skills: Vec<&str> = skills.iter().filter_map(Value::as_str).collect();
            lines.push(format!("  skills: {}", skills.join(", ")));
        }
        lines.push(format!("  read_first: {}", read_first.join(", ")));
        lines.push(format!("  verify: {verify}"));
        lines.push(format!(
            "  must_haves: {}",
            serde_json::to_string(&must_haves).unwrap_or_default()
        ));
    }
    lines.join("\n")
}

/// The CLI runner for `gate preview` / `state gate --preview`.
pub(crate) fn run_gate_preview(flags: Flags, use_json: bool, t0: Instant) -> Option<ExitCode> {
    if !keys_known(&flags, &["lane", "no-lane", "preview"]) {
        return None;
    }
    if !bool_flag_ok(&flags, "no-lane") {
        return None;
    }
    let ctx = match go("gate preview", use_json, t0)? {
        Ok(c) => c,
        Err(code) => return Some(code),
    };
    let out = run_gate_preview_body(&ctx.root, &flags, use_json);
    finish(&ctx, out)
}

fn held_by_other_feature(root: &Path, id: &str, feature: &str) -> Option<String> {
    let file = crate::verbs::cells::resolve_cell_file(root, id)?;
    let held: Value = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
    let holder = held.get("feature").and_then(Value::as_str)?;
    if holder == feature {
        return None;
    }
    let kind = if file == crate::verbs::cells::cell_file(root, id) {
        "live"
    } else {
        "archived"
    };
    Some(format!(
        "gate preview: cell id \"{id}\" is already held by the {kind} cell of feature \"{holder}\". FIX: rename the id in plan.md, then re-run bee gate --preview."
    ))
}

/// Root-parameterized body for tests and CLI.
pub(crate) fn run_gate_preview_body(root: &Path, flags: &Flags, _use_json: bool) -> R2<Out> {
    let (lane_feature, no_lane) = match mutation_lane_selector(flags, "gate preview") {
        Ok(v) => v,
        Err(Err2::Msg(m)) => return Ok(Out::Thrown(m)),
        Err(Err2::Ex) => return Err(Err2::Ex),
    };
    let scope = resolve_mutation_lock_scope(root, lane_feature.as_deref(), no_lane)?;
    let workflows = list_workflows(root)?;
    let locks = acquire_mutation_locks(root, &scope, &workflows)?;
    let mut target =
        resolve_mutation_target(root, lane_feature.as_deref(), "gate preview", no_lane)?;
    let lane_note = target.lane_note();

    let feature = target
        .record()
        .get("feature")
        .filter(|v| truthy(v))
        .map(js_disp);
    let Some(feature) = feature else {
        return Ok(Out::Thrown(
            "gate preview: no active feature to preview plan for. FIX: start a feature before previewing gate packet."
                .to_string(),
        ));
    };
    let plan_path = advisor_plan_path(root, &feature);
    let bytes = match std::fs::read(&plan_path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Out::Thrown(format!(
                "gate preview: plan.md does not exist for feature \"{feature}\" at {}. FIX: create plan.md with current slice cells before previewing.",
                plan_path.display()
            )));
        }
        Err(e) => {
            return Ok(Out::Thrown(format!(
                "gate preview: could not read plan.md ({}).",
                io_read_reason(&plan_path, &e)
            )));
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let cells = match parse_plan_packets(&text, Some(root)) {
        Ok(c) => c,
        Err(e) => return Ok(Out::Thrown(format!("gate preview: {e}"))),
    };
    let clashes: Vec<String> = cells
        .iter()
        .filter_map(|c| c.get("id").and_then(Value::as_str))
        .filter_map(|id| held_by_other_feature(root, id, &feature))
        .collect();
    if !clashes.is_empty() {
        return Ok(Out::Thrown(clashes.join("\n")));
    }
    let role_plan = match parse_role_plan(root, &text) {
        Ok(rp) => rp,
        Err(e) => return Ok(Out::Thrown(format!("gate preview: {e}"))),
    };
    let plan_sha256 = compute_plan_sha256(&bytes);

    let mut preview_map = Map::new();
    preview_map.insert("feature".into(), json!(feature));
    preview_map.insert("plan_sha256".into(), json!(plan_sha256));
    preview_map.insert("previewed_at".into(), json!(now_iso()));
    preview_map.insert("cells".into(), Value::Array(cells.clone()));
    if let Some(rp) = &role_plan {
        preview_map.insert("role_plan".into(), rp.clone());
    }
    let preview_val = Value::Object(preview_map.clone());

    target
        .record_mut()
        .insert("gate_preview".into(), preview_val.clone());
    let record = target.record().clone();
    write_through_projection(root, &target, &record, &[])?;
    drop(locks);

    let class = target
        .record()
        .get("route")
        .and_then(|r| r.get("class"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let warnings = crate::verbs::plan_group::warning_lines(&crate::verbs::plan_group::plan_report(
        &plan_path,
        &text,
        class.as_deref(),
    ));
    let text_out = format!(
        "{}{lane_note}{warnings}",
        render_preview_text(&feature, &cells, &plan_sha256, role_plan.as_ref())
    );
    Ok(Out::Emit(preview_val, text_out, 0))
}

pub(crate) fn plan_has_packet(text: &str) -> bool {
    find_cells_section(text).and_then(extract_fenced_json).is_some()
}

pub(crate) fn plan_checks_exempt(root: &Path, record: &Map<String, Value>, feature: &str) -> bool {
    let mode = record
        .get("mode")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| {
            record
                .get("route")
                .and_then(|r| r.get("lane"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .or_else(|| crate::verbs::drivers::feature_route(root, feature).ok().flatten());
    matches!(mode.as_deref(), Some("tiny") | Some("small") | Some("docs"))
}

pub(crate) fn preview_is_current(record: &Map<String, Value>, feature: &str, plan: &[u8]) -> bool {
    record.get("gate_preview").is_some_and(|preview| {
        preview.get("feature").and_then(Value::as_str) == Some(feature)
            && preview.get("plan_sha256").and_then(Value::as_str) == Some(compute_plan_sha256(plan).as_str())
    })
}

/// Refusal text when gate shape approval is attempted without a fresh preview.
pub(crate) fn gate_preview_refusal(
    root: &Path,
    record: &Map<String, Value>,
    lane: Option<&str>,
) -> Option<String> {
    let feature = match lane {
        Some(l) => l.to_string(),
        None => record.get("feature").filter(|v| truthy(v)).map(js_disp)?,
    };
    if plan_checks_exempt(root, record, &feature) {
        return None;
    }

    let plan_path = advisor_plan_path(root, &feature);
    let bytes = match std::fs::read(&plan_path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Some(format!(
                "gate: approval refused \u{2014} plan.md does not exist for feature \"{feature}\" at {}. FIX: create plan.md with current slice cells and run `bee gate --preview` before approving the shape gate.",
                plan_path.display()
            ));
        }
        Err(e) => {
            return Some(format!(
                "gate: approval refused \u{2014} plan.md is present but could not be read ({})",
                io_read_reason(&plan_path, &e)
            ));
        }
    };
    let current_sha256 = compute_plan_sha256(&bytes);
    let preview = match record.get("gate_preview") {
        Some(Value::Object(m)) => m,
        _ => {
            return Some(format!(
                "gate: approval refused \u{2014} missing gate preview for feature \"{feature}\". FIX: run `bee gate --preview` to review the execution packet before approving the shape gate."
            ));
        }
    };
    if preview.get("feature").map(js_disp).as_deref() != Some(&feature) {
        return Some(format!(
            "gate: approval refused \u{2014} gate preview feature mismatch for \"{feature}\". FIX: run `bee gate --preview` for this feature."
        ));
    }
    let preview_sha256 = preview
        .get("plan_sha256")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if preview_sha256 != current_sha256 {
        return Some(format!(
            "gate: approval refused \u{2014} stale gate preview for feature \"{feature}\" (plan.md changed since preview was generated). FIX: run `bee gate --preview` to preview the updated cell packet before approving the shape gate."
        ));
    }
    None
}

pub(crate) fn read_set_refusal(
    root: &Path,
    record: &Map<String, Value>,
    lane: Option<&str>,
) -> Option<String> {
    let feature = match lane {
        Some(l) => l.to_string(),
        None => record.get("feature").filter(|v| truthy(v)).map(js_disp)?,
    };
    let feature = feature.as_str();
    if plan_checks_exempt(root, record, feature) {
        return None;
    }
    let base = crate::verbs::status_full::find_granted_worktree_for_feature(root, feature)
        .map(|(_, worktree_root)| PathBuf::from(worktree_root))
        .unwrap_or_else(|| root.to_path_buf());
    let context_path = base.join("docs").join("history").join(feature).join("CONTEXT.md");
    let shown = format!("docs/history/{feature}/CONTEXT.md");
    let remedy = format!(
        "FIX: run `bee knowledge context --work {feature}` and `bee knowledge search --text \"<topic>\"`, write the section (skills/bee-shaping/references/context-template.md), or add `<!-- bee:no-read-set: <reason> -->` for a CONTEXT.md written before the read set existed."
    );
    let text = match std::fs::read_to_string(&context_path) {
        Ok(t) => t,
        Err(e) => {
            return Some(format!(
                "gate: approval refused \u{2014} {shown} could not be read at {} ({}). {remedy}",
                context_path.display(),
                io_read_reason(&context_path, &e)
            ));
        }
    };
    if text.contains("<!-- bee:no-read-set:") {
        return None;
    }
    let Some(paths) = crate::verbs::drivers::parse_read_set(&text) else {
        return Some(format!(
            "gate: approval refused \u{2014} {shown} has no \"## Read set\" section. {remedy}"
        ));
    };
    for path in paths {
        let on_disk = path.starts_with("docs/knowledge/") && base.join(&path).exists();
        if !on_disk {
            return Some(format!(
                "gate: approval refused \u{2014} {shown} read set names `{path}`, which is not a docs/knowledge/ path on disk. FIX: fix the path or remove the row."
            ));
        }
    }
    None
}

/// Helper to get the approved cell packet for a feature from its lane or state record.
pub(crate) fn get_approved_preview_packet(root: &Path, feature: &str) -> Option<Map<String, Value>> {
    let lane_file = root.join(".bee").join("lanes").join(format!("{feature}.json"));
    if let Ok(text) = std::fs::read_to_string(&lane_file)
        && let Ok(Value::Object(m)) = serde_json::from_str(&text)
            && let Some(Value::Object(p)) = m.get("approved_cell_packet").or_else(|| m.get("gate_preview")) {
                if let Some(v) = p.get("feature").filter(|v| truthy(v))
                    && js_disp(v) != feature {
                        return None;
                    }
                return Some(p.clone());
            }
    let state_file = root.join(".bee").join("state.json");
    if let Ok(text) = std::fs::read_to_string(&state_file)
        && let Ok(Value::Object(m)) = serde_json::from_str(&text)
            && m.get("feature").map(js_disp).as_deref() == Some(feature)
                && let Some(Value::Object(p)) = m.get("approved_cell_packet").or_else(|| m.get("gate_preview")) {
                    if let Some(v) = p.get("feature").filter(|v| truthy(v))
                        && js_disp(v) != feature {
                            return None;
                        }
                    return Some(p.clone());
                }
    None
}

fn get_approved_preview_cells(root: &Path, feature: &str) -> Option<Vec<Value>> {
    let packet = get_approved_preview_packet(root, feature)?;
    match packet.get("cells") {
        Some(Value::Array(cells)) => Some(cells.clone()),
        _ => None,
    }
}

#[allow(dead_code)]
pub(crate) fn get_approved_role_plan(root: &Path, feature: &str) -> Option<Value> {
    let packet = get_approved_preview_packet(root, feature)?;
    packet.get("role_plan").cloned()
}

/// Verify that an incoming cell being added matches the approved preview packet.
pub(crate) fn check_cell_matches_approved_preview(
    root: &Path,
    feature: &str,
    cell: &Value,
) -> Result<(), String> {
    let Some(approved_packet) = get_approved_preview_packet(root, feature) else {
        return Ok(()); // no approved preview (e.g. tiny/docs lane)
    };
    let Some(Value::Array(approved_cells)) = approved_packet.get("cells") else {
        return Ok(());
    };

    let plan_path = advisor_plan_path(root, feature);
    if plan_path.exists() {
        let bytes = match std::fs::read(&plan_path) {
            Ok(b) => b,
            Err(e) => {
                return Err(format!(
                    "addCells: could not read plan.md ({})",
                    io_read_reason(&plan_path, &e)
                ));
            }
        };
        let current_sha256 = compute_plan_sha256(&bytes);
        if let Some(approved_sha256) = approved_packet.get("plan_sha256").and_then(Value::as_str)
            && !approved_sha256.is_empty() && approved_sha256 != current_sha256 {
                return Err(format!(
                    "addCells: approved gate preview is stale for feature \"{feature}\" (plan.md changed since preview was approved). FIX: run `bee gate --preview` and re-approve the shape gate before adding cells."
                ));
            }
    }

    let Some(id) = cell.get("id").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    let Some(approved) = approved_cells
        .iter()
        .find(|c| c.get("id").and_then(|v| v.as_str()) == Some(id))
    else {
        return Err(format!(
            "addCells: cell \"{id}\" was not declared in the approved gate preview packet."
        ));
    };

    let mismatch = |field: &str| -> String {
        format!(
            "addCells: cell \"{id}\" differs from approved preview packet ({field} mismatch). FIX: copy {field} for cell {id} verbatim from the approved packet in docs/history/{feature}/plan.md."
        )
    };

    let inc_action = cell.get("action").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let app_action = approved.get("action").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if inc_action != app_action {
        return Err(mismatch("action"));
    }

    let inc_verify = cell.get("verify").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let app_verify = approved.get("verify").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if inc_verify != app_verify {
        return Err(mismatch("verify"));
    }

    let inc_files = cell.get("files");
    let app_files = approved.get("files");
    if inc_files != app_files {
        return Err(mismatch("files"));
    }

    if cell.get("skills") != approved.get("skills") {
        return Err(mismatch("skills"));
    }

    let inc_rf = cell.get("read_first");
    let app_rf = approved.get("read_first");
    if inc_rf != app_rf {
        return Err(mismatch("read_first"));
    }

    let inc_mh = cell.get("must_haves");
    let app_mh = approved.get("must_haves");
    if inc_mh != app_mh {
        return Err(mismatch("must_haves"));
    }

    let inc_title = cell.get("title").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let app_title = approved.get("title").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if inc_title != app_title {
        return Err(mismatch("title"));
    }

    let inc_lane = cell.get("lane").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let app_lane = approved.get("lane").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if inc_lane != app_lane {
        return Err(mismatch("lane"));
    }

    let inc_role = cell.get("role").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let app_role = approved.get("role").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    if inc_role != app_role {
        return Err(mismatch("role"));
    }

    Ok(())
}

/// Verify that an incoming batch array matches the approved preview packet.
pub(crate) fn check_batch_matches_approved_preview(
    root: &Path,
    feature: &str,
    cells: &[Value],
) -> Result<(), String> {
    let Some(approved_cells) = get_approved_preview_cells(root, feature) else {
        return Ok(());
    };
    for cell in cells {
        check_cell_matches_approved_preview(root, feature, cell)?;
    }
    let batched: HashSet<&str> = cells
        .iter()
        .filter_map(|c| c.get("id").and_then(Value::as_str))
        .collect();
    let mut missing: Vec<&str> = Vec::new();
    for id in approved_cells
        .iter()
        .filter_map(|c| c.get("id").and_then(Value::as_str))
        .filter(|id| !batched.contains(id))
    {
        if crate::verbs::cells::read_cell(root, id).map_err(|_| {
            format!("addCells: could not read stored cell \"{id}\" while checking the approved gate preview packet.")
        })?.is_none()
        {
            missing.push(id);
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "addCells: approved gate preview packet cell(s) {} are neither in this batch nor already in the cell store. FIX: include every packet cell that is not stored yet in this batch, or add it in its own batch first.",
            missing.join(", ")
        ));
    }
    Ok(())
}
