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

    for cell in &cells {
        let Some(map) = cell.as_object() else {
            continue;
        };
        let id = map.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
        let role = map.get("role").and_then(|v| v.as_str()).unwrap_or("").trim();
        if !id.is_empty()
            && !role.is_empty()
            && role != "test"
            && !crate::verbs::cells::proof::has_dependent_with_role_test(&cells, id, false)
        {
            problems.push(format!(
                "cell \"{id}\" has role \"{role}\" with no role \"test\" cell depending on it. FIX: add a role \"test\" cell with deps [\"{id}\"]"
            ));
        }
    }

    if !problems.is_empty() {
        return Err(PlanPacketError::Problems(problems));
    }
    Ok(cells)
}

/// Parse and validate the exact cell packet from plan.md.
pub(crate) fn parse_plan_packets(text: &str) -> Result<Vec<Value>, String> {
    parse_plan_packets_problems(text).map_err(|err| match err {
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
    let cells = match parse_plan_packets(&text) {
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
        .or_else(|| crate::verbs::drivers::feature_route(root, &feature).ok().flatten());
    let is_exempt = matches!(mode.as_deref(), Some("tiny") | Some("small") | Some("docs"));
    if is_exempt {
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
    let is_exempt = matches!(mode.as_deref(), Some("tiny") | Some("small") | Some("docs"));
    if is_exempt {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn write_state_file(root: &Path, content: &str) {
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        std::fs::write(root.join(".bee").join("state.json"), content).unwrap();
    }

    fn waive_read_set(root: &Path, feature: &str) {
        let dir = root.join("docs").join("history").join(feature);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("CONTEXT.md"), "<!-- bee:no-read-set: fixture -->\n").unwrap();
    }

    fn write_plan(root: &Path, feature: &str, content: &str) -> PathBuf {
        let dir = root.join("docs").join("history").join(feature);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan.md");
        std::fs::write(&path, content).unwrap();
        path
    }

    fn sample_plan_with_cells(feature: &str, cells_json: &str) -> String {
        format!(
            "# Plan: {feature}\n\n## Load-bearing claims\n\n| # | Claim | Label | Anchor | Verbatim evidence |\n|---|---|---|---|---|\n| 1 | c | read | src/lib.rs:1 | fn test |\n\n## Cells, current slice preview\n\n```json\n{cells_json}\n```\n\n## Open Questions\n\n(none)\n"
        )
    }

    #[test]
    fn preview_shows_the_skills_of_a_cell_beside_its_files() {
        let with = json!({ "id": "c1", "files": ["src/lib.rs"], "skills": ["bee-principle-red-before-green", "bee-hive"] });
        let text = render_preview_text("f", &[with], "sha", None);
        assert!(
            text.contains("  files: src/lib.rs\n  skills: bee-principle-red-before-green, bee-hive\n"),
            "{text}"
        );

        let without = json!({ "id": "c1", "files": ["src/lib.rs"] });
        let text = render_preview_text("f", &[without], "sha", None);
        assert!(!text.contains("skills:"), "{text}");
    }

    #[test]
    fn plan_packet_refuses_a_bad_skills_value() {
        let cells = json!([{
            "id": "c1", "feature": "f", "title": "t", "lane": "tiny", "role": "test",
            "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": {}, "verify": "cargo test -p bee",
            "skills": ["bee-principle-red-before-gren"]
        }]);
        let err = parse_plan_packets(&sample_plan_with_cells("f", &cells.to_string())).unwrap_err();
        assert!(err.contains("cell \"c1\" field \"skills\" "), "{err}");
        assert!(err.contains("bee-principle-red-before-green"), "{err}");
    }

    #[test]
    fn pihp_gate_packet_preview_renders_action_files_read_first_must_haves_and_exact_verify() {
        let tmp = tmp_root();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn test() {}\n").unwrap();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"demo-feat","mode":"standard","approved_gates":{"shape":false,"execution":false}}"#,
        );
        let cells = json!([
            {
                "id": "c1",
                "feature": "demo-feat",
                "title": "Do thing 1",
                "lane": "standard",
                "role": "code",
                "action": "Implement the core parser",
                "files": ["src/parser.rs"],
                "read_first": ["docs/spec.md"],
                "must_haves": {
                    "truths": ["Parser handles all tokens"],
                    "why": "test fixture",
                    "out_of_scope": []
                },
                "verify": "cargo test -p bee parse_test"
            },
            {
                "id": "c1-test",
                "feature": "demo-feat",
                "title": "Test thing 1",
                "lane": "standard",
                "role": "test",
                "deps": ["c1"],
                "action": "Test the core parser",
                "files": ["src/parser.rs"],
                "read_first": ["docs/spec.md"],
                "must_haves": {
                    "truths": ["Parser tests pass"],
                    "why": "test fixture",
                    "out_of_scope": []
                },
                "verify": "cargo test -p bee parse_test"
            }
        ]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&cells).unwrap()));

        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Emit(val, text, code) = out else {
            panic!("expected Out::Emit");
        };
        assert_eq!(code, 0);
        assert!(text.contains("Implement the core parser"), "shows action: {text}");
        assert!(text.contains("src/parser.rs"), "shows files: {text}");
        assert!(text.contains("docs/spec.md"), "shows read_first: {text}");
        assert!(text.contains("Parser handles all tokens"), "shows must_haves: {text}");
        assert!(text.contains("cargo test -p bee parse_test"), "shows exact verify: {text}");

        assert_eq!(val["feature"], json!("demo-feat"));
        assert!(val["plan_sha256"].is_string());
        assert_eq!(val["cells"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn pihp_gate_packet_refuses_zero_cells_and_preserves_one_and_seven_cells() {
        let tmp = tmp_root();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn test() {}\n").unwrap();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"demo-feat","mode":"standard"}"#,
        );

        // Zero cells: refuses
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", "[]"));
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else {
            panic!("zero cells must refuse");
        };
        assert!(err.contains("zero cells"), "{err}");

        // One cell: succeeds
        let one_cell = json!([
            {
                "id": "c1",
                "feature": "demo-feat",
                "title": "Title 1",
                "lane": "standard",
                "role": "test",
                "action": "Action 1",
                "files": ["src/f1.rs"],
                "read_first": [],
                "must_haves": { "truths": ["truth 1"], "why": "test fixture", "out_of_scope": [] },
                "verify": "cargo test -p bee t1"
            }
        ]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&one_cell).unwrap()));
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Emit(val, _, _) = out else {
            panic!("one cell must succeed");
        };
        assert_eq!(val["cells"].as_array().unwrap().len(), 1);

        // Seven cells: succeeds and preserves every packet
        let mut seven_cells = Vec::new();
        for i in 1..=7 {
            let role = if i == 7 { "test" } else { "code" };
            let deps = if i == 7 {
                json!(["c1", "c2", "c3", "c4", "c5", "c6"])
            } else {
                json!([])
            };
            seven_cells.push(json!({
                "id": format!("c{i}"),
                "feature": "demo-feat",
                "title": format!("Title {i}"),
                "lane": "standard",
                "role": role,
                "deps": deps,
                "action": format!("Action {i}"),
                "files": [format!("src/f{i}.rs")],
                "read_first": [],
                "must_haves": { "truths": [format!("truth {i}")], "why": "test fixture", "out_of_scope": [] },
                "verify": format!("cargo test -p bee t{i}")
            }));
        }
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&seven_cells).unwrap()));
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Emit(val, _, _) = out else {
            panic!("seven cells must succeed");
        };
        assert_eq!(val["cells"].as_array().unwrap().len(), 7);
        for i in 0..7 {
            assert_eq!(val["cells"][i]["id"], format!("c{}", i + 1));
        }
    }

    fn write_lane_packet(root: &Path, feature: &str, cells: &Value) {
        let dir = root.join(".bee").join("lanes");
        std::fs::create_dir_all(&dir).unwrap();
        let lane = json!({
            "feature": feature,
            "phase": "swarming",
            "mode": "standard",
            "approved_gates": { "shape": true, "execution": true },
            "approved_cell_packet": { "feature": feature, "cells": cells }
        });
        std::fs::write(dir.join(format!("{feature}.json")), serde_json::to_string(&lane).unwrap()).unwrap();
    }

    fn write_stored_cell(root: &Path, cell: &Value) {
        let dir = root.join(".bee").join("cells");
        std::fs::create_dir_all(&dir).unwrap();
        let id = cell["id"].as_str().unwrap();
        std::fs::write(dir.join(format!("{id}.json")), serde_json::to_string(cell).unwrap()).unwrap();
    }

    #[test]
    fn pihp_gate_packet_batch_accepts_only_the_new_cells_of_a_revised_packet() {
        let tmp = tmp_root();
        let root = tmp.path();
        let cell = |i: u32| {
            json!({
                "id": format!("c{i}"),
                "feature": "feat-rev",
                "title": format!("Title {i}"),
                "lane": "standard",
                "role": "code",
                "action": format!("Action {i}"),
                "files": [format!("src/f{i}.rs")],
                "read_first": [],
                "must_haves": { "truths": [format!("truth {i}")], "why": "test fixture", "out_of_scope": [] },
                "verify": format!("cargo test -p bee t{i}")
            })
        };
        let packet = json!([cell(1), cell(2), cell(3)]);
        write_lane_packet(root, "feat-rev", &packet);
        write_stored_cell(root, &cell(1));

        check_batch_matches_approved_preview(root, "feat-rev", &[cell(2), cell(3)])
            .expect("only the not-yet-stored packet cells must be accepted");
        check_batch_matches_approved_preview(root, "feat-rev", &[cell(1), cell(2), cell(3)])
            .expect("the whole packet must still be accepted");

        let err = check_batch_matches_approved_preview(root, "feat-rev", &[cell(3)])
            .expect_err("omitting an unstored packet cell must refuse");
        assert!(err.contains("c2"), "refusal must name the missing cell: {err}");
        assert!(!err.contains("c1"), "a stored packet cell is not missing: {err}");

        let mut undeclared = cell(4);
        undeclared["action"] = json!("Action 4");
        let err = check_batch_matches_approved_preview(root, "feat-rev", &[cell(2), cell(3), undeclared])
            .expect_err("an undeclared cell must still refuse");
        assert!(err.contains("was not declared in the approved gate preview packet"), "{err}");

        let mut mismatched = cell(2);
        mismatched["verify"] = json!("cargo test -p bee other");
        let err = check_batch_matches_approved_preview(root, "feat-rev", &[mismatched, cell(3)])
            .expect_err("a mismatched packet cell must still refuse");
        assert!(err.contains("verify mismatch"), "{err}");
    }

    #[test]
    fn pihp_gate_packet_refuses_missing_execution_field() {
        let tmp = tmp_root();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn test() {}\n").unwrap();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"demo-feat","mode":"standard"}"#,
        );
        let flags = parse_flags(&["--no-lane"]).unwrap().0;

        // Missing verify
        let no_verify = json!([{
            "id": "c1", "feature": "demo-feat", "title": "t", "lane": "standard", "role": "code",
            "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"] }
        }]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&no_verify).unwrap()));
        let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() else { panic!() };
        assert!(err.contains("missing required field \"verify\""), "{err}");

        // Missing files
        let no_files = json!([{
            "id": "c1", "feature": "demo-feat", "title": "t", "lane": "standard", "role": "code",
            "action": "a", "files": [], "read_first": [], "must_haves": { "truths": ["t"] }, "verify": "cargo test -p bee"
        }]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&no_files).unwrap()));
        let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() else { panic!() };
        assert!(err.contains("missing required field \"files\""), "{err}");

        // Missing action
        let no_action = json!([{
            "id": "c1", "feature": "demo-feat", "title": "t", "lane": "standard", "role": "code",
            "action": "", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"] }, "verify": "cargo test -p bee"
        }]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&no_action).unwrap()));
        let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() else { panic!() };
        assert!(err.contains("missing required field \"action\""), "{err}");

        // Missing must_haves.truths on standard lane
        let no_truths = json!([{
            "id": "c1", "feature": "demo-feat", "title": "t", "lane": "standard", "role": "code",
            "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": {}, "verify": "cargo test -p bee"
        }]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&no_truths).unwrap()));
        let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() else { panic!() };
        assert!(err.contains("requires non-empty must_haves.truths"), "{err}");
    }

    fn why_and_out_of_scope_plan(lane: &str, must_haves: Value) -> String {
        let cells = json!([
            {
                "id": "c1", "feature": "demo-feat", "title": "t", "lane": lane, "role": "code",
                "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": must_haves,
                "verify": "cargo test -p bee"
            },
            {
                "id": "c1-test", "feature": "demo-feat", "title": "t test", "lane": lane, "role": "test",
                "deps": ["c1"], "action": "a test", "files": ["src/lib.rs"], "read_first": [],
                "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] },
                "verify": "cargo test -p bee"
            }
        ]);
        sample_plan_with_cells("demo-feat", &serde_json::to_string(&cells).unwrap())
    }

    fn why_and_out_of_scope_err(lane: &str, must_haves: Value) -> String {
        parse_plan_packets(&why_and_out_of_scope_plan(lane, must_haves))
            .expect_err("the packet should be refused")
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_missing_why_is_reported_by_key() {
        for lane in ["standard", "high-risk"] {
            let err = why_and_out_of_scope_err(
                lane,
                json!({ "truths": ["t"], "out_of_scope": [] }),
            );
            assert!(
                err.contains(&format!(
                    "cell \"c1\" requires non-empty must_haves.why for lane \"{lane}\""
                )),
                "{err}"
            );
            assert!(!err.contains("must_haves.out_of_scope"), "{err}");
            assert!(!err.contains("must_haves.truths"), "{err}");
        }
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_empty_string_why_is_reported_by_key() {
        for why in ["", "   \n\t"] {
            let err = why_and_out_of_scope_err(
                "standard",
                json!({ "truths": ["t"], "why": why, "out_of_scope": [] }),
            );
            assert!(err.contains("requires non-empty must_haves.why"), "{why:?}: {err}");
            assert!(!err.contains("must_haves.out_of_scope"), "{err}");
        }
        let err = why_and_out_of_scope_err(
            "standard",
            json!({ "truths": ["t"], "why": 7, "out_of_scope": [] }),
        );
        assert!(err.contains("requires non-empty must_haves.why"), "{err}");
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_missing_out_of_scope_is_reported_by_key() {
        for lane in ["standard", "high-risk"] {
            let err = why_and_out_of_scope_err(
                lane,
                json!({ "truths": ["t"], "why": "it matters" }),
            );
            assert!(
                err.contains(&format!(
                    "cell \"c1\" requires must_haves.out_of_scope (array of strings) for lane \"{lane}\""
                )),
                "{err}"
            );
            assert!(!err.contains("must_haves.why"), "{err}");
        }
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_non_array_out_of_scope_is_reported_by_key() {
        for out_of_scope in [json!("nothing"), json!({}), json!(null), json!(["ok", 3])] {
            let err = why_and_out_of_scope_err(
                "standard",
                json!({ "truths": ["t"], "why": "it matters", "out_of_scope": out_of_scope }),
            );
            assert!(
                err.contains("requires must_haves.out_of_scope (array of strings)"),
                "{out_of_scope}: {err}"
            );
            assert!(!err.contains("must_haves.why"), "{err}");
        }
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_both_missing_reports_both_keys() {
        let err = why_and_out_of_scope_err("high-risk", json!({ "truths": ["t"] }));
        assert!(err.contains("must_haves.why"), "{err}");
        assert!(err.contains("must_haves.out_of_scope"), "{err}");
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_empty_out_of_scope_array_passes() {
        for lane in ["standard", "high-risk"] {
            let cells = parse_plan_packets(&why_and_out_of_scope_plan(
                lane,
                json!({ "truths": ["t"], "why": "it matters", "out_of_scope": [] }),
            ))
            .unwrap_or_else(|e| panic!("{lane}: {e}"));
            assert_eq!(cells.len(), 2);
        }
        parse_plan_packets(&why_and_out_of_scope_plan(
            "standard",
            json!({ "truths": ["t"], "why": "it matters", "out_of_scope": ["the add path"] }),
        ))
        .unwrap();
    }

    #[test]
    fn plan_packet_why_and_out_of_scope_not_required_on_tiny_and_small() {
        for lane in ["tiny", "small"] {
            parse_plan_packets(&why_and_out_of_scope_plan(lane, json!({})))
                .unwrap_or_else(|e| panic!("{lane}: {e}"));
            parse_plan_packets(&why_and_out_of_scope_plan(lane, json!({ "truths": ["t"] })))
                .unwrap_or_else(|e| panic!("{lane}: {e}"));
        }
    }

    #[test]
    fn gate_preview_why_and_out_of_scope_refuses_a_standard_packet_without_them() {
        let tmp = tmp_root();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn test() {}\n").unwrap();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"demo-feat","mode":"standard"}"#,
        );
        waive_read_set(root, "demo-feat");
        let flags = parse_flags(&["--no-lane"]).unwrap().0;

        write_plan(root, "demo-feat", &why_and_out_of_scope_plan("standard", json!({ "truths": ["t"] })));
        let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() else {
            panic!("preview should refuse a packet without why and out_of_scope")
        };
        assert!(err.contains("must_haves.why"), "{err}");
        assert!(err.contains("must_haves.out_of_scope"), "{err}");

        write_plan(
            root,
            "demo-feat",
            &why_and_out_of_scope_plan(
                "standard",
                json!({ "truths": ["t"], "why": "it matters", "out_of_scope": [] }),
            ),
        );
        if let Out::Thrown(err) = run_gate_preview_body(root, &flags, false).unwrap() {
            panic!("preview should accept why and an empty out_of_scope: {err}");
        }
    }

    #[test]
    fn pihp_gate_packet_shape_approval_refuses_missing_and_stale_preview() {
        let tmp = tmp_root();
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src").join("lib.rs"), "fn test() {}\n").unwrap();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"demo-feat","mode":"standard","approved_gates":{"shape":false,"execution":false}}"#,
        );
        let cell_pkt = json!([
            {
                "id": "c1", "feature": "demo-feat", "title": "t", "lane": "standard", "role": "code",
                "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo test -p bee"
            },
            {
                "id": "c1-test", "feature": "demo-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"],
                "action": "test", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo test -p bee"
            }
        ]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&cell_pkt).unwrap()));
        waive_read_set(root, "demo-feat");

        // 1. Approval without preview -> refuses missing preview
        let gate_flags = parse_flags(&["--no-lane", "--name", "shape", "--approved", "true"]).unwrap().0;
        let out = run_gate_body(root, &gate_flags).unwrap();
        let Out::Thrown(err) = out else { panic!("missing preview must refuse shape approval") };
        assert!(err.contains("missing gate preview"), "{err}");

        // 2. Run preview -> succeeds
        let preview_flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &preview_flags, false).unwrap();
        let Out::Emit(..) = out else { panic!("preview must succeed") };

        // 3. Approval now succeeds
        let out = run_gate_body(root, &gate_flags).unwrap();
        let Out::Emit(..) = out else { panic!("approval must succeed after preview") };

        // 4. Modify plan -> preview becomes stale
        let cell_pkt2 = json!([
            {
                "id": "c1", "feature": "demo-feat", "title": "t modified", "lane": "standard", "role": "code",
                "action": "a modified", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo test -p bee"
            },
            {
                "id": "c1-test", "feature": "demo-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"],
                "action": "test", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo test -p bee"
            }
        ]);
        write_plan(root, "demo-feat", &sample_plan_with_cells("demo-feat", &serde_json::to_string(&cell_pkt2).unwrap()));

        // Approval refuses stale preview
        let out = run_gate_body(root, &gate_flags).unwrap();
        let Out::Thrown(err) = out else { panic!("stale preview must refuse shape approval") };
        assert!(err.contains("stale gate preview"), "{err}");

        // 5. Re-run preview -> approval succeeds again
        let out = run_gate_preview_body(root, &preview_flags, false).unwrap();
        let Out::Emit(..) = out else { panic!("re-preview must succeed") };
        let out = run_gate_body(root, &gate_flags).unwrap();
        let Out::Emit(..) = out else { panic!("approval must succeed after re-preview") };
    }

    #[test]
    fn pihp_gate_packet_gate_and_advisor_read_feature_worktree_plan() {
        let tmp = tmp_root();
        let main_root = tmp.path().join("main");
        let wt_root = tmp.path().join("wt-feat");
        std::fs::create_dir_all(&main_root).unwrap();
        std::fs::create_dir_all(&wt_root).unwrap();

        // Main store has worktree grants and git setup
        std::fs::create_dir_all(main_root.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            main_root.join(".bee").join("runtime").join("worktree-grants.json"),
            r#"{"wt-feat": true}"#,
        ).unwrap();

        // git worktrees dir in main
        let git_wt = main_root.join(".git").join("worktrees").join("wt-feat");
        std::fs::create_dir_all(&git_wt).unwrap();
        let wt_git_file = wt_root.join(".git");
        std::fs::write(&wt_git_file, format!("gitdir: {}\n", git_wt.display())).unwrap();
        std::fs::write(git_wt.join("gitdir"), format!("{}\n", wt_git_file.display())).unwrap();

        // Worktree identity in wt_root
        std::fs::create_dir_all(wt_root.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            wt_root.join(".bee").join("runtime").join("worktree-identity.json"),
            r#"{"feature":"feat-x"}"#,
        ).unwrap();

        // Main checkout has NO plan.md for feat-x
        // Worktree HAS plan.md for feat-x
        let cell_pkt = json!([{
            "id": "c1", "feature": "feat-x", "title": "t", "lane": "standard", "role": "code",
            "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"] }, "verify": "cargo test -p bee"
        }]);
        let wt_plan_path = write_plan(&wt_root, "feat-x", &sample_plan_with_cells("feat-x", &serde_json::to_string(&cell_pkt).unwrap()));

        // advisor_plan_path resolves the worktree plan
        let resolved = advisor_plan_path(&main_root, "feat-x");
        assert_eq!(resolved, wt_plan_path, "advisor_plan_path must resolve to worktree plan");

        // advisor_ref_anchors hashes the worktree plan
        let anchors = advisor_ref_anchors(&main_root, &json!("feat-x"));
        assert_ne!(anchors["plan_sha256"], json!(ADVISOR_PLAN_ABSENT_SENTINEL));
    }

    #[test]
    fn pihp_gate_packet_gate_and_advisor_resolve_worktree_plan_when_both_main_and_worktree_plans_exist() {
        let tmp = tmp_root();
        let main_root = tmp.path().join("main");
        let wt_root = tmp.path().join("wt-feat");
        std::fs::create_dir_all(&main_root).unwrap();
        std::fs::create_dir_all(&wt_root).unwrap();

        std::fs::create_dir_all(main_root.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            main_root.join(".bee").join("runtime").join("worktree-grants.json"),
            r#"{"wt-feat": true}"#,
        ).unwrap();

        let git_wt = main_root.join(".git").join("worktrees").join("wt-feat");
        std::fs::create_dir_all(&git_wt).unwrap();
        let wt_git_file = wt_root.join(".git");
        std::fs::write(&wt_git_file, format!("gitdir: {}\n", git_wt.display())).unwrap();
        std::fs::write(git_wt.join("gitdir"), format!("{}\n", wt_git_file.display())).unwrap();

        std::fs::create_dir_all(wt_root.join(".bee").join("runtime")).unwrap();
        std::fs::write(
            wt_root.join(".bee").join("runtime").join("worktree-identity.json"),
            r#"{"feature":"feat-x"}"#,
        ).unwrap();

        // Both main checkout and worktree have plan.md for feat-x with different contents
        let main_plan_path = write_plan(&main_root, "feat-x", "# Main Plan (Stale)\n");
        let cell_pkt = json!([{
            "id": "c1", "feature": "feat-x", "title": "t", "lane": "standard", "role": "code",
            "action": "a", "files": ["src/lib.rs"], "read_first": [], "must_haves": { "truths": ["t"] }, "verify": "cargo test -p bee"
        }]);
        let wt_plan_path = write_plan(&wt_root, "feat-x", &sample_plan_with_cells("feat-x", &serde_json::to_string(&cell_pkt).unwrap()));

        assert!(main_plan_path.exists());
        assert!(wt_plan_path.exists());

        // advisor_plan_path MUST resolve to the worktree plan, NEVER main checkout plan
        let resolved = advisor_plan_path(&main_root, "feat-x");
        assert_eq!(resolved, wt_plan_path, "advisor_plan_path must resolve to worktree plan even when main plan also exists");
        assert_ne!(resolved, main_plan_path);

        // advisor_ref_anchors hashes the worktree plan, not the main plan
        let wt_bytes = std::fs::read(&wt_plan_path).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&wt_bytes);
        let expected_wt_sha = format!("{:x}", hasher.finalize());

        let anchors = advisor_ref_anchors(&main_root, &json!("feat-x"));
        assert_eq!(anchors["plan_sha256"], json!(expected_wt_sha));
    }

    #[test]
    fn pihp_gate_packet_high_risk_approval_refuses_missing_plan() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"feat-high","mode":"high-risk","approved_gates":{"shape":false,"execution":false}}"#,
        );
        // NO plan.md is created
        waive_read_set(root, "feat-high");
        let gate_flags = parse_flags(&["--no-lane", "--name", "shape", "--approved", "true"]).unwrap().0;
        let out = run_gate_body(root, &gate_flags).unwrap();
        let Out::Thrown(err) = out else { panic!("missing plan.md in high-risk lane must refuse shape approval") };
        assert!(err.contains("plan.md does not exist"), "{err}");
        assert!(err.contains("feat-high"), "{err}");
    }

    fn write_test_config(root: &Path, team_obj: Value) {
        std::fs::create_dir_all(root.join(".bee")).unwrap();
        let cfg = json!({
            "team": team_obj
        });
        std::fs::write(root.join(".bee").join("config.json"), serde_json::to_string(&cfg).unwrap()).unwrap();
    }

    #[test]
    fn test_v2_role_plan_preview_stores_and_displays_valid_role_assignments() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard","approved_gates":{"shape":false,"execution":false}}"#,
        );
        let team = json!({
            "my-rt": {
                "code": { "description": "write the code" },
                "test": { "description": "test the code" }
            }
        });
        write_test_config(root, team);

        // Compute expected sha:
        // canonical rows sorted by role:
        // [{"description":"write the code","role":"code"},{"description":"test the code","role":"test"}]
        let canonical_rows = json!([
            {"description":"write the code","role":"code"},
            {"description":"test the code","role":"test"}
        ]);
        let mut hasher = Sha256::new();
        hasher.update(serde_json::to_vec(&canonical_rows).unwrap());
        let expected_sha = format!("{:x}", hasher.finalize());

        let plan_text = format!(r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "{expected_sha}",
  "stages": [
    {{"stage":"implementation","classification":"required","role":"code","reason":"build features"}},
    {{"stage":"qa","classification":"conditional","role":"test","condition":"tests are needed","reason":"verify features"}}
  ]
}}
```

## Cells, current slice preview

```json
[
  {{
    "id": "c1",
    "feature": "v2-feat",
    "title": "Do thing",
    "lane": "standard",
    "role": "code",
    "action": "Implement it",
    "files": ["src/main.rs"],
    "read_first": [],
    "must_haves": {{ "truths": ["It works"], "why": "test fixture", "out_of_scope": [] }},
    "verify": "cargo check"
  }},
  {{
    "id": "c1-test",
    "feature": "v2-feat",
    "title": "Test thing",
    "lane": "standard",
    "role": "test",
    "deps": ["c1"],
    "action": "Test it",
    "files": ["src/main.rs"],
    "read_first": [],
    "must_haves": {{ "truths": ["It tests"], "why": "test fixture", "out_of_scope": [] }},
    "verify": "cargo check"
  }}
]
```
"#);
        write_plan(root, "v2-feat", &plan_text);

        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Emit(val, text, code) = out else {
            panic!("expected Out::Emit");
        };
        assert_eq!(code, 0);

        // Stored role_plan in preview JSON:
        let role_plan = val.get("role_plan").expect("preview must contain role_plan");
        assert_eq!(role_plan["schema_version"], "1.0");
        assert_eq!(role_plan["runtime"], "my-rt");
        assert_eq!(role_plan["roster_sha256"], json!(expected_sha));
        let stages = role_plan["stages"].as_array().unwrap();
        assert_eq!(stages.len(), 2);

        // Visibility in text output:
        assert!(text.contains("my-rt"), "text must show runtime: {text}");
        assert!(text.contains(&expected_sha), "text must show roster sha: {text}");
        assert!(text.contains("implementation"), "text must show stage: {text}");
        assert!(text.contains("required"), "text must show classification: {text}");
        assert!(text.contains("code"), "text must show role: {text}");
        assert!(text.contains("tests are needed"), "text must show condition: {text}");
        assert!(text.contains("verify features"), "text must show reason: {text}");
    }

    #[test]
    fn test_v2_role_plan_refuses_missing_role_section() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard"}"#,
        );
        let plan_text = r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Cells, current slice preview

```json
[
  {
    "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code",
    "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  },
  {
    "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"],
    "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  }
]
```
"#;
        write_plan(root, "v2-feat", plan_text);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_required"), "{err}");
    }

    #[test]
    fn test_role_section_without_v2_refuses() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v1-feat","mode":"standard"}"#,
        );
        let plan_text = r#"---
artifact_contract: bee-plan/v1
mode: standard
---

# Plan: v1-feat

## Role assignments

```json
{}
```

## Cells, current slice preview

```json
[
  {
    "id": "c1", "feature": "v1-feat", "title": "t", "lane": "standard", "role": "code",
    "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  },
  {
    "id": "c1-test", "feature": "v1-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"],
    "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  }
]
```
"#;
        write_plan(root, "v1-feat", plan_text);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_requires_v2"), "{err}");
    }

    #[test]
    fn test_v2_role_plan_refuses_duplicate_sections() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard"}"#,
        );
        let plan_text = r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{}
```

## Role assignments

```json
{}
```

## Cells, current slice preview

```json
[
  {
    "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code",
    "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  },
  {
    "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"],
    "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check"
  }
]
```
"#;
        write_plan(root, "v2-feat", plan_text);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_duplicate_section"), "{err}");
    }

    #[test]
    fn test_v2_role_plan_refuses_malformed_json_and_unknown_fields() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard"}"#,
        );
        write_test_config(root, json!({ "my-rt": { "code": { "description": "desc" } } }));

        // 1. Malformed JSON
        let plan_bad_json = r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{ invalid json
```

## Cells, current slice preview

```json
[
  { "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" },
  { "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" }
]
```
"#;
        write_plan(root, "v2-feat", plan_bad_json);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_malformed"), "{err}");

        // 2. Unknown field in top-level
        let plan_unknown_top = r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "abc",
  "stages": [],
  "unexpected_extra": true
}
```

## Cells, current slice preview

```json
[
  { "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" },
  { "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" }
]
```
"#;
        write_plan(root, "v2-feat", plan_unknown_top);
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_unknown_field"), "{err}");
    }

    #[test]
    fn test_v2_role_plan_refuses_duplicate_stages_and_unconfigured_roles() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard"}"#,
        );
        write_test_config(root, json!({ "my-rt": { "code": { "description": "desc" } } }));

        let canonical_rows = json!([{"description":"desc","role":"code"}]);
        let mut hasher = Sha256::new();
        hasher.update(serde_json::to_vec(&canonical_rows).unwrap());
        let expected_sha = format!("{:x}", hasher.finalize());

        // 1. Duplicate stages
        let plan_dup_stage = format!(r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "{expected_sha}",
  "stages": [
    {{"stage":"build","classification":"required","role":"code","reason":"r1"}},
    {{"stage":"build","classification":"required","role":"code","reason":"r2"}}
  ]
}}
```

## Cells, current slice preview

```json
[
  {{ "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }},
  {{ "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }}
]
```
"#);
        write_plan(root, "v2-feat", &plan_dup_stage);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_duplicate_stage"), "{err}");

        // 2. Unconfigured role
        let plan_unconf = format!(r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "{expected_sha}",
  "stages": [
    {{"stage":"build","classification":"required","role":"code","reason":"r1"}},
    {{"stage":"deploy","classification":"required","role":"ghost-role","reason":"r2"}}
  ]
}}
```

## Cells, current slice preview

```json
[
  {{ "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }},
  {{ "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }}
]
```
"#);
        write_plan(root, "v2-feat", &plan_unconf);
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_unconfigured_role"), "{err}");
    }

    #[test]
    fn test_v2_role_plan_refuses_stale_roster_and_incomplete_coverage() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v2-feat","mode":"standard"}"#,
        );
        write_test_config(root, json!({
            "my-rt": {
                "code": { "description": "desc1" },
                "test": { "description": "desc2" }
            }
        }));

        let canonical_rows = json!([{"description":"desc1","role":"code"},{"description":"desc2","role":"test"}]);
        let mut hasher = Sha256::new();
        hasher.update(serde_json::to_vec(&canonical_rows).unwrap());
        let expected_sha = format!("{:x}", hasher.finalize());

        // 1. Stale roster sha
        let plan_stale_sha = format!(r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef",
  "stages": [
    {{"stage":"build","classification":"required","role":"code","reason":"r1"}},
    {{"stage":"qa","classification":"required","role":"test","reason":"r2"}}
  ]
}}
```

## Cells, current slice preview

```json
[
  {{ "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }},
  {{ "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }}
]
```
"#);
        write_plan(root, "v2-feat", &plan_stale_sha);
        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_roster_stale"), "{err}");

        // 2. Incomplete coverage (omits "test" role from stages)
        let plan_incomplete = format!(r#"---
artifact_contract: bee-plan/v2
mode: standard
---

# Plan: v2-feat

## Role assignments

```json
{{
  "schema_version": "1.0",
  "runtime": "my-rt",
  "roster_sha256": "{expected_sha}",
  "stages": [
    {{"stage":"build","classification":"required","role":"code","reason":"r1"}}
  ]
}}
```

## Cells, current slice preview

```json
[
  {{ "id": "c1", "feature": "v2-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }},
  {{ "id": "c1-test", "feature": "v2-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": {{ "truths": ["t"], "why": "test fixture", "out_of_scope": [] }}, "verify": "cargo check" }}
]
```
"#);
        write_plan(root, "v2-feat", &plan_incomplete);
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Thrown(err) = out else { panic!("expected Out::Thrown") };
        assert!(err.contains("role_plan_incomplete_coverage"), "{err}");
    }

    #[test]
    fn test_legacy_plan_without_role_plan_keeps_byte_identical_behavior() {
        let tmp = tmp_root();
        let root = tmp.path();
        write_state_file(
            root,
            r#"{"schema_version":"1.0","phase":"planning","feature":"v1-feat","mode":"standard"}"#,
        );
        let legacy_plan = sample_plan_with_cells("v1-feat", r#"[
  { "id": "c1", "feature": "v1-feat", "title": "t", "lane": "standard", "role": "code", "action": "a", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" },
  { "id": "c1-test", "feature": "v1-feat", "title": "t test", "lane": "standard", "role": "test", "deps": ["c1"], "action": "test", "files": ["src/main.rs"], "read_first": [], "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] }, "verify": "cargo check" }
]"#);
        write_plan(root, "v1-feat", &legacy_plan);

        let flags = parse_flags(&["--no-lane"]).unwrap().0;
        let out = run_gate_preview_body(root, &flags, false).unwrap();
        let Out::Emit(val, text, 0) = out else { panic!("expected Out::Emit") };
        assert!(val.get("role_plan").is_none(), "legacy preview must have no role_plan key");
        assert!(!text.contains("Role plan"), "legacy text output must not contain Role plan");
    }

    #[test]
    fn test_preview_mismatch_refusals_name_field_and_plan_path() {
        let tmp = tmp_root();
        let root = tmp.path();
        let base_cell = json!({
            "id": "c1",
            "feature": "feat-preview",
            "title": "Title 1",
            "lane": "standard",
            "role": "code",
            "action": "Action 1",
            "files": ["src/lib.rs"],
            "read_first": ["docs/spec.md"],
            "must_haves": { "truths": ["truth 1"] },
            "verify": "cargo test -p bee"
        });
        write_state_file(
            root,
            &serde_json::to_string(&json!({
                "schema_version": "1.0",
                "phase": "planning",
                "feature": "feat-preview",
                "mode": "standard",
                "approved_cell_packet": {
                    "feature": "feat-preview",
                    "cells": [base_cell]
                }
            })).unwrap(),
        );

        let test_cases: [(&str, Value); 9] = [
            ("skills", json!(["bee-principle-red-before-green"])),
            ("action", json!("Action diff")),
            ("verify", json!("cargo test diff")),
            ("files", json!(["src/diff.rs"])),
            ("read_first", json!(["docs/diff.md"])),
            ("must_haves", json!({ "truths": ["truth diff"] })),
            ("title", json!("Title diff")),
            ("lane", json!("tiny")),
            ("role", json!("test")),
        ];

        for (field, diff_val) in test_cases {
            let mut incoming = base_cell.clone();
            incoming[field] = diff_val;
            let err = check_cell_matches_approved_preview(root, "feat-preview", &incoming).unwrap_err();
            let expected_prefix = format!("addCells: cell \"c1\" differs from approved preview packet ({field} mismatch).");
            assert!(
                err.starts_with(&expected_prefix),
                "expected prefix {expected_prefix}, got {err}"
            );
            let expected_fix = format!("FIX: copy {field} for cell c1 verbatim from the approved packet in docs/history/feat-preview/plan.md.");
            assert!(
                err.contains(&expected_fix),
                "expected fix {expected_fix}, got {err}"
            );
            assert!(
                err.contains("docs/history/feat-preview/plan.md"),
                "expected plan path in {err}"
            );
        }
    }

    fn pairing_cell(id: &str, role: &str, deps: &[&str]) -> Value {
        json!({
            "id": id, "feature": "demo-feat", "title": "t", "lane": "standard", "role": role, "deps": deps,
            "action": "a", "files": ["src/lib.rs"], "read_first": [],
            "must_haves": { "truths": ["t"], "why": "test fixture", "out_of_scope": [] },
            "verify": "cargo test -p bee"
        })
    }

    fn pairing_result(cells: Value) -> Result<Vec<Value>, String> {
        parse_plan_packets(&sample_plan_with_cells("demo-feat", &serde_json::to_string(&cells).unwrap()))
    }

    #[test]
    fn pairing_code_cell_without_test_cell_is_refused_by_id() {
        let err = pairing_result(json!([pairing_cell("c-solo", "code", &[])])).expect_err("unpaired code cell must be refused");
        assert!(err.contains("cell \"c-solo\" has role \"code\" with no role \"test\" cell depending on it"), "{err}");
        assert!(err.contains("FIX: add a role \"test\" cell with deps [\"c-solo\"]"), "{err}");
    }

    #[test]
    fn pairing_code_cell_with_dependent_test_cell_passes() {
        let cells = pairing_result(json!([pairing_cell("c1", "code", &[]), pairing_cell("c1-test", "test", &["c1"])]))
            .unwrap_or_else(|e| panic!("paired packet must pass: {e}"));
        assert_eq!(cells.len(), 2);
    }

    #[test]
    fn pairing_test_cell_on_another_id_leaves_code_cell_unpaired() {
        let err = pairing_result(json!([
            pairing_cell("c1", "code", &[]),
            pairing_cell("c2", "code", &[]),
            pairing_cell("c2-test", "test", &["c2"])
        ]))
        .expect_err("c1 has no tester");
        assert!(err.contains("cell \"c1\" has role \"code\""), "{err}");
        assert!(!err.contains("cell \"c2\" has role"), "{err}");
    }

    #[test]
    fn pairing_docs_only_cell_needs_a_test_cell_too() {
        let err = pairing_result(json!([pairing_cell("d1", "docs", &[])])).expect_err("docs cell must be paired");
        assert!(err.contains("cell \"d1\" has role \"docs\" with no role \"test\" cell"), "{err}");
        pairing_result(json!([pairing_cell("d1", "docs", &[]), pairing_cell("d1-test", "test", &["d1"])]))
            .unwrap_or_else(|e| panic!("paired docs packet must pass: {e}"));
    }
}
