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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::skillstation_group::principles_on_hub;

    fn engine_with_agents(dir: &Path) -> Engine {
        let e = Engine::from_plugin_root(dir.to_path_buf());
        std::fs::create_dir_all(&e.templates_agents_dir).unwrap();
        for (name, body) in [
            ("bee-forager.md.tmpl", "---\nmodel: {{TIER_MODEL}}\n---\ngather\n"),
            ("bee-scout.md.tmpl", "---\nmodel: {{TIER_MODEL}}\n---\nextract\n"),
            ("bee-guard.md.tmpl", "---\nmodel: {{TIER_MODEL}}\n---\nreview\n"),
        ] {
            std::fs::write(e.templates_agents_dir.join(name), body).unwrap();
        }
        e
    }

    fn engine_with_all_agents(dir: &Path) -> Engine {
        let e = Engine::from_plugin_root(dir.to_path_buf());
        std::fs::create_dir_all(&e.templates_agents_dir).unwrap();
        for (name, body) in [
            (
                "bee-worker.md.tmpl",
                "---\nname: bee-worker\ndescription: build worker\ntools: Read, Edit\nmodel: {{TIER_MODEL}}\n---\n\nbuild body\n",
            ),
            (
                "bee-forager.md.tmpl",
                "---\nname: bee-forager\ndescription: gather worker\ntools: Read\nmodel: {{TIER_MODEL}}\n---\n\ngather body\n",
            ),
            (
                "bee-scout.md.tmpl",
                "---\nname: bee-scout\ndescription: extract worker\ntools: Read\nmodel: {{TIER_MODEL}}\n---\n\nextract body\n",
            ),
            (
                "bee-guard.md.tmpl",
                "---\nname: bee-guard\ndescription: review worker\ntools: Read, Bash\nmodel: {{TIER_MODEL}}\n---\n\nreview body\n",
            ),
        ] {
            std::fs::write(e.templates_agents_dir.join(name), body).unwrap();
        }
        e
    }

    #[test]
    fn defaults_apply_without_config() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        assert_eq!(resolve_agent_model(&repo, "bee-scout").as_deref(), Some("haiku"));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("sonnet"));
        assert_eq!(resolve_agent_model(&repo, "bee-worker").as_deref(), Some("sonnet"));
        assert_eq!(resolve_agent_model(&repo, "bee-guard").as_deref(), Some("opus"));
    }

    /// An agent bee has no role list for renders nothing — the `None` arm of
    /// `roles_for_agent`, which used to be the unmapped-tier arm.
    #[test]
    fn an_unknown_agent_resolves_no_model() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        assert_eq!(resolve_agent_model(&repo, "bee-nope"), None);
    }

    #[test]
    fn explicit_null_review_falls_back_to_generation_but_cli_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        let write = |cfg: Value| {
            std::fs::write(repo.join(".bee").join("config.json"), cfg.to_string()).unwrap()
        };
        write(json!({"models":{"claude":{"review":null,"generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-guard").as_deref(), Some("sonnet-x"));
        write(json!({"models":{"claude":{"review":{"kind":"cli","command":"x"}}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-guard"), None);
        write(json!({"models":{"claude":{"generation":{"model":"  m  "}}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("m"));
        // An invalid shape leaves the default standing.
        write(json!({"models":{"claude":{"generation":42}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("sonnet"));
        // bee-scout declares ONE role and must NOT fall through: a null
        // extraction slot removes its file rather than handing it the
        // generation model.
        write(json!({"models":{"claude":{"extraction":null,"generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-scout"), None);
    }

    /// The capability the whole rebase exists for: a host configures a role
    /// name of its own under `team.<runtime>`, an agent declares it, and
    /// the rendered agent file pins that model — no bee code knows the name.
    /// The role list is declared here rather than in `AGENT_ROLES_BY_NAME`
    /// because WHICH names bee publishes is a separate decision (D3); the
    /// mechanism this test pins is the resolver path, not the name list.
    #[test]
    fn a_host_configured_role_name_reaches_the_rendered_model() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        std::fs::write(
            repo.join(".bee").join("config.json"),
            json!({"models":{"claude":{"docs":"a-model-good-at-docs"}}})
            .to_string(),
        )
        .unwrap();
        assert_eq!(
            resolve_agent_model_generic(&repo, &["docs"], "claude", AGENT_TIER_DEFAULTS_CLAUDE)
                .as_deref(),
            Some("a-model-good-at-docs")
        );
        // Unconfigured heads yield to the next name; the walk is the shared
        // resolver's, not a second one here.
        assert_eq!(
            resolve_agent_model_generic(
                &repo,
                &["test", "docs"],
                "claude",
                AGENT_TIER_DEFAULTS_CLAUDE
            )
            .as_deref(),
            Some("a-model-good-at-docs")
        );
    }

    #[test]
    fn plan_renders_unconditionally_and_never_removes_a_known_agent() {
        let dir = tempfile::tempdir().unwrap();
        let engine = engine_with_agents(dir.path());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();

        let items = compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo));
        let paths: Vec<&str> = items.iter().map(|i| i["path"].as_str().unwrap()).collect();
        assert_eq!(
            paths,
            vec![
                ".claude/agents/bee-forager.md",
                ".claude/agents/bee-guard.md",
                ".claude/agents/bee-scout.md"
            ]
        );

        // agent-model-unpin D1: the render needs no model, and a legacy
        // `model: {{TIER_MODEL}}` template line is dropped, never shipped.
        for it in &items {
            let agent = it["agent"].as_str().unwrap();
            let rendered = render_claude_agent_file(&engine, agent, principles_on_hub(&repo)).unwrap();
            assert!(
                !rendered.contains("model:"),
                "rendered {agent} still carries a model pin: {rendered}"
            );
            let target = repo.join(".claude").join("agents").join(format!("{agent}.md"));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, rendered).unwrap();
        }
        assert!(compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo)).is_empty());

        // agent-model-unpin D2: a cli-shaped review slot used to remove its
        // file; the file no longer names a model, so the slot's shape is
        // irrelevant and the plan settles.
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        std::fs::write(
            repo.join(".bee").join("config.json"),
            json!({"models":{"claude":{"review":{"kind":"cli","command":"x"}}}}).to_string(),
        )
        .unwrap();
        assert!(compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo)).is_empty());

        // The regression that motivated D2: a herded generation slot keeps
        // bee-forager.md (it removed it before, stranding the still-native
        // code/test roles without their execution agent).
        std::fs::write(
            repo.join(".bee").join("config.json"),
            json!({"models":{"claude":{"generation":{"kind":"herding","agent":"agy-flash"}}}})
                .to_string(),
        )
        .unwrap();
        assert!(compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo)).is_empty());

        // gather-reads-the-read-slot D6: the same holds for the slot
        // bee-forager now asks for FIRST. A herding-shaped `read` slot opens a
        // pane instead of a subagent, and it still must not remove the
        // rendered bee-forager file — that file carries the read-only tool
        // permissions no bare general-purpose type can express.
        std::fs::write(
            repo.join(".bee").join("config.json"),
            json!({"models":{"claude":{"read":{"kind":"herding","agent":"agy-flash"}}}})
                .to_string(),
        )
        .unwrap();
        assert!(compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo)).is_empty());
        assert!(repo.join(".claude").join("agents").join("bee-forager.md").exists());

        // An unknown template (no AGENT_ROLES_BY_NAME entry) still renders
        // nothing, and a stale copy of it is still removed.
        std::fs::write(
            engine.templates_agents_dir.join("bee-mystery.md.tmpl"),
            "---\n---\nmystery\n",
        )
        .unwrap();
        let target = repo.join(".claude").join("agents").join("bee-mystery.md");
        std::fs::write(&target, "stale").unwrap();
        let items = compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo));
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["action"], "remove_agent_file");
        assert_eq!(items[0]["agent"], "bee-mystery");
    }

    #[test]
    fn hub_mode_appends_the_fetch_tool_to_the_tools_line_and_settles_after_apply() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::from_plugin_root(dir.path().to_path_buf());
        std::fs::create_dir_all(&engine.templates_agents_dir).unwrap();
        std::fs::write(
            engine.templates_agents_dir.join("bee-scout.md.tmpl"),
            "---\nname: bee-scout\ntools: Read, Grep\n---\nbody\n",
        )
        .unwrap();
        std::fs::write(
            engine.templates_agents_dir.join("bee-guard.md.tmpl"),
            "---\nname: bee-guard\n---\nbody\n",
        )
        .unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        let plain = render_claude_agent_file(&engine, "bee-scout", principles_on_hub(&repo)).unwrap();
        assert_eq!(plain, "---\nname: bee-scout\ntools: Read, Grep\n---\nbody\n");
        std::fs::write(
            repo.join(".bee/config.json"),
            r#"{"skillstation":{"principles":"hub"}}"#,
        )
        .unwrap();
        let hub = render_claude_agent_file(&engine, "bee-scout", principles_on_hub(&repo)).unwrap();
        assert_eq!(
            hub,
            "---\nname: bee-scout\ntools: Read, Grep, mcp__skillstation__skill_get\n---\nbody\n"
        );
        let bare = render_claude_agent_file(&engine, "bee-guard", principles_on_hub(&repo)).unwrap();
        assert_eq!(bare, "---\nname: bee-guard\n---\nbody\n");
        for agent in ["bee-scout", "bee-guard"] {
            let target = repo.join(".claude/agents").join(format!("{agent}.md"));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(&target, render_claude_agent_file(&engine, agent, principles_on_hub(&repo)).unwrap())
                .unwrap();
        }
        assert!(compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo)).is_empty());
    }

    #[test]
    fn sync_record_names_present_files_and_the_codex_note() {
        let dir = tempfile::tempdir().unwrap();
        let engine = engine_with_agents(dir.path());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let rec = compute_agents_sync_record(&engine, &repo, &json!("1.2.3"));
        assert_eq!(rec["bee_version"], "1.2.3");
        assert_eq!(rec["files"].as_array().unwrap().len(), 3);
        assert_eq!(rec["rendered_from"]["extraction"], "haiku");
        assert_eq!(rec["codex"]["agents"].as_array().unwrap().len(), 0);
        assert!(rec["codex"]["note"].as_str().unwrap().contains("AO11"));
    }

    /// Regression test for F7: generated onboarding metadata must describe
    /// configurable Codex roles and transports rather than asserting universal
    /// lack of per-agent model selection, must document read-only CLI fallback
    /// and capability-dependent native dispatch, and must disclaim effective-model
    /// verification.
    #[test]
    fn codex_onboarding_note_describes_configurable_transports_without_obsolete_claims() {
        let dir = tempfile::tempdir().unwrap();
        let engine = engine_with_agents(dir.path());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let rec = compute_agents_sync_record(&engine, &repo, &json!("1.2.3"));
        let note = rec["codex"]["note"]
            .as_str()
            .expect("codex note must be a string");

        // Absence of obsolete universal claims:
        assert!(
            !note.contains("Codex has no per-agent model selection"),
            "obsolete claim: note must not state Codex has no per-agent model selection (got: {note})"
        );
        assert!(
            !note.contains("DEFAULT_MODELS.codex is all-null by design"),
            "obsolete claim: note must not claim DEFAULT_MODELS.codex is all-null by design (got: {note})"
        );

        // Independent expected supported statements:
        assert!(
            note.contains("configurable roles and transports")
                || (note.contains("configurable") && note.contains("transport")),
            "note must explain configurable roles and transports (got: {note})"
        );
        assert!(
            note.contains("read-only CLI fallback"),
            "note must explain read-only CLI fallback (got: {note})"
        );
        assert!(
            note.contains("capability-dependent native dispatch"),
            "note must explain capability-dependent native dispatch (got: {note})"
        );
        assert!(
            note.contains("without effective-model proof")
                || (note.contains("effective-model") && note.contains("proof")),
            "note must disclose lack of effective-model proof (got: {note})"
        );
        assert!(
            note.contains("unconfigured") && note.contains("null"),
            "note must describe unconfigured null defaults (got: {note})"
        );
        assert!(
            note.contains("No agent files are rendered under .agents/ (AO11)"),
            "note must preserve absence of rendered agent files under .agents/ (got: {note})"
        );
    }

    /// gather-reads-the-read-slot D4: `bee-forager` declares `["read",
    /// "generation"]`, so a host that configures a `read` slot sees it in the
    /// rendered agent file, and a host that never heard of `read` renders
    /// exactly the bytes it rendered before. The walk is the shared
    /// resolver's — nothing here re-implements the fall-through.
    #[test]
    fn bee_forager_pins_the_read_slot_and_falls_through_to_generation() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".bee")).unwrap();
        let write = |cfg: Value| {
            std::fs::write(repo.join(".bee").join("config.json"), cfg.to_string()).unwrap()
        };

        write(json!({"models":{"claude":{"read":"haiku-r","generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("haiku-r"));
        assert_eq!(resolve_agent_model(&repo, "bee-worker").as_deref(), Some("sonnet-x"));

        write(json!({"models":{"claude":{"extraction":"haiku","generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("sonnet-x"));

        write(json!({"models":{"claude":{"read":null,"generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager").as_deref(), Some("sonnet-x"));

        write(json!({"models":{"claude":{"read":{"kind":"cli","command":"x"},"generation":"sonnet-x"}}}));
        assert_eq!(resolve_agent_model(&repo, "bee-forager"), None);
    }

    #[test]
    fn retired_agent_files_are_planned_for_removal_with_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let engine = engine_with_all_agents(dir.path());
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".claude").join("agents")).unwrap();
        std::fs::write(repo.join(".claude").join("agents").join("bee-build.md"), "old").unwrap();

        let claude_plan = compute_agent_file_plan(&engine, &repo, principles_on_hub(&repo));
        let retired_claude = claude_plan.iter().find(|i| i["agent"] == "bee-build").unwrap();
        assert_eq!(retired_claude["action"], "remove_agent_file");
        assert_eq!(retired_claude["replacement"], "bee-worker");
    }
}
