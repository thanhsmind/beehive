use super::source::Engine;
use super::templates::{
    AGENT_ROLES_BY_NAME, AGENT_TIER_DEFAULTS_CLAUDE, CODEX_AGENTS_NOTE,
};
use super::util::{exists, read_dir_sorted, read_json_if_exists, read_text_if_exists};
use crate::verbs::drivers::{normalize_tier_value, resolve_role, Resolved};
use serde_json::{json, Map, Value};
use std::path::Path;

/// listTemplateAgents (l. 1919): `*.md.tmpl`, sorted.
pub fn list_template_agents(engine: &Engine) -> Vec<String> {
    if !exists(&engine.templates_agents_dir) {
        return Vec::new();
    }
    read_dir_sorted(&engine.templates_agents_dir)
        .into_iter()
        .filter(|e| e.is_file && e.name.ends_with(".md.tmpl"))
        .map(|e| e.name)
        .collect()
}

/// The ordered ROLE LIST an agent declares (model-role-split D2/D3).
///
/// `None` is a template with no entry in `AGENT_ROLES_BY_NAME` at all — an
/// agent bee does not know — and its file is never rendered, exactly as an
/// unmapped tier was never rendered before.
pub fn roles_for_agent(agent_name: &str) -> Option<&'static [&'static str]> {
    AGENT_ROLES_BY_NAME.iter().find(|(n, _)| *n == agent_name).map(|(_, roles)| *roles)
}

fn agent_models(repo_root: &Path, runtime_key: &str, seed: &[(&str, &str)]) -> Map<String, Value> {
    let mut config = read_json_if_exists(&repo_root.join(".bee").join("config.json"));
    if let Some(Value::Object(ref mut map)) = config {
        crate::verbs::drivers::fold_team_key(map);
    }
    let raw_runtime = config
        .as_ref()
        .filter(|c| c.is_object())
        .and_then(|c| c.get("team"))
        .filter(|m| m.is_object())
        .and_then(|m| m.get(runtime_key))
        .and_then(|c| c.as_object())
        .cloned();

    let mut slice: Map<String, Value> = seed
        .iter()
        .map(|(role, model)| ((*role).to_string(), Value::String((*model).to_string())))
        .collect();
    if let Some(raw) = raw_runtime {
        for (role, value) in &raw {
            if let Some(normalized) = normalize_tier_value(Some(value)) {
                slice.insert(role.clone(), normalized);
            }
        }
    }
    let mut models = Map::new();
    models.insert(runtime_key.to_string(), Value::Object(slice));
    models
}

/// Resolve an agent's declared roles into the model its file pins.
///
/// Only a resolved MODEL renders a file. A role that resolves to a cli
/// command, a herding router, an inherited session model or nothing at all is
/// not a model name, so the file is skipped and a stale copy removed — the
/// same outcome the old local resolver reached by returning `None` for
/// everything that was not `Slot::Model`.
///
/// The purpose passed to `resolve_role` is `"cell"`: these agent files are
/// what a cell dispatch runs as. It is not observable here — a cli slot maps
/// to no model under every purpose — but naming the honest purpose keeps the
/// call readable next to prepare's.
fn resolve_agent_model_generic(
    repo_root: &Path,
    roles: &[&str],
    runtime_key: &str,
    seed: &[(&str, &str)],
) -> Option<String> {
    let models = agent_models(repo_root, runtime_key, seed);
    match resolve_role(&models, roles, runtime_key, "cell") {
        Resolved::Model { model, .. } | Resolved::Native { model, .. } => Some(model),
        _ => None,
    }
}

/// The model `.claude/agents/<agent>.md` pins, resolved from the roles that
/// agent declares. Replaces `resolveAgentTierModel` (l. 1980).
pub fn resolve_agent_model(repo_root: &Path, agent_name: &str) -> Option<String> {
    let roles = roles_for_agent(agent_name)?;
    resolve_agent_model_generic(repo_root, roles, "claude", AGENT_TIER_DEFAULTS_CLAUDE)
}

/// agent-model-unpin D1: the Claude agent file carries NO model pin — the
/// dispatch door's `model` param is the one model authority (it overrides
/// frontmatter in the harness), so the render needs no resolved model and a
/// slot's shape (herding/cli/null) can no longer remove the file. `None` is
/// only an agent bee does not know (`AGENT_ROLES_BY_NAME` has no entry) —
/// that template is never rendered, exactly as before. A `{{TIER_MODEL}}`
/// line in a stale template copy is dropped rather than shipped verbatim.
pub fn render_claude_agent_file(engine: &Engine, agent_name: &str, hub: bool) -> Option<String> {
    roles_for_agent(agent_name)?;
    let source =
        read_text_if_exists(&engine.templates_agents_dir.join(format!("{agent_name}.md.tmpl")));
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        if line.contains("{{TIER_MODEL}}") {
            continue;
        }
        match line.strip_prefix("tools:") {
            Some(_) if hub => {
                let (body, eol) = match line.strip_suffix('\n') {
                    Some(b) => (b, "\n"),
                    None => (line, ""),
                };
                out.push_str(body);
                out.push_str(", mcp__skillstation__skill_get");
                out.push_str(eol);
            }
            _ => out.push_str(line),
        }
    }
    Some(out)
}

/// computeAgentFilePlan (l. 2018): byte-compare each rendered template
/// against the target; a role list that resolves to no model skips the render
/// and removes a stale copy.
pub fn compute_agent_file_plan(engine: &Engine, repo_root: &Path, hub: bool) -> Vec<Value> {
    let mut items = Vec::new();
    for tmpl_name in list_template_agents(engine) {
        let agent_name = tmpl_name.trim_end_matches(".md.tmpl").to_string();
        let rel_path = format!(".claude/agents/{agent_name}.md");
        let target = repo_root.join(".claude").join("agents").join(format!("{agent_name}.md"));
        // agent-model-unpin D1/D2: a known agent renders UNCONDITIONALLY —
        // no model resolve, so a herded/cli/null slot keeps the file (the
        // dispatch payload's model param is the authority). Removal is only
        // for a template bee does not know.
        match render_claude_agent_file(engine, &agent_name, hub) {
            Some(rendered) => {
                if read_text_if_exists(&target) != rendered {
                    items.push(
                        json!({"action": "sync_agent_file", "path": rel_path, "agent": agent_name}),
                    );
                }
            }
            None => {
                if exists(&target) {
                    items.push(
                        json!({"action": "remove_agent_file", "path": rel_path, "agent": agent_name}),
                    );
                }
            }
        }
    }
    for (old_name, new_name) in super::templates::RETIRED_AGENT_NAMES {
        let rel_path = format!(".claude/agents/{old_name}.md");
        let target = repo_root.join(".claude").join("agents").join(format!("{old_name}.md"));
        if exists(&target) {
            items.push(json!({
                "action": "remove_agent_file",
                "path": rel_path,
                "agent": old_name,
                "replacement": new_name,
            }));
        }
    }
    items
}

pub fn compute_agents_sync_record(engine: &Engine, repo_root: &Path, bee_version: &Value) -> Value {
    let mut files: Vec<Value> = Vec::new();
    let mut rendered_from = Map::new();
    for tmpl_name in list_template_agents(engine) {
        let agent_name = tmpl_name.trim_end_matches(".md.tmpl").to_string();
        let head_role = roles_for_agent(&agent_name).and_then(|r| r.first().copied());
        if let Some(model) = resolve_agent_model(repo_root, &agent_name) {
            files.push(json!(format!(".claude/agents/{agent_name}.md")));
            if let Some(role) = head_role {
                rendered_from.insert(role.to_string(), json!(model));
            }
        }
    }
    json!({
        "bee_version": bee_version,
        "files": files,
        "rendered_from": Value::Object(rendered_from),
        "codex": { "agents": [], "note": CODEX_AGENTS_NOTE },
    })
}
