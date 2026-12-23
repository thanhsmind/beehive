// onboard::plan — computePlan and the managed-hash ledger.
//
// Provenance: onboard_bee.mjs listTemplateHelpers (l. 1794),
// listTemplateLibModules (l. 1826), listSourceExpertise (l. 1848, RECURSIVE
// since expertise gained progressive disclosure), listTemplatePrompts
// (l. 1871), listTemplateStatusline (l. 1882), listPluginHooks (l. 2070),
// computePlan (l. 3006), coreChangesNeeded (l. 3389), buildHookVersions
// (l. 3397), buildManagedVersions (l. 3408) and subsetManaged (l. 3476).
//
// Plan-item key order is load-bearing: `--json` prints the plan verbatim
// (contract C2), so every item is built with an ordered map in the same
// order the JS object literal declares.

use super::agents::{compute_agent_file_plan, compute_opencode_agent_file_plan};
use super::hooks_wiring as hw;
use super::merge::{
    agents_block_present, claude_md_has_dispatch_section, claude_md_imports_agents,
    extract_agents_block, extract_gitignore_block, gitignore_block_present,
    host_shell_is_powershell, normalize_gitignore_for_compare, render_agents_block,
    render_gitattributes_block, render_gitignore_block,
};
use super::migration::{detect_worktree_migration, WorktreeMigration};
use super::notices::{self, has_prose_outside_block};
use super::render::{
    render_skill_bytes, runtime_for_target_kind, validate_skill_markers, walk_skill_tree, Walk,
};
use super::skills::{
    blocked_source_identity_skill_sync, compute_design_sync, compute_skill_sync,
    design_picked, frontmatter_description, frontmatter_disables_model, is_hub_served, SkillSync,
    HUB_SERVED_SKILLS, PRINCIPLE_PREFIX,
};
use super::source::{read_source_release_identity, Engine};
use super::apply::skill_stamp_items;
use super::templates as T;
use super::util::{
    exists, hash_file, is_under, join_rel, lstat_if_exists, read_dir_sorted,
    read_dir_sorted_checked, read_json_if_exists, read_text_if_exists, realpath, sha256_str,
};
use crate::jsjson;
use super::unmarked::{kept_link_row, Links};
use crate::verbs::skillstation_group::{
    carries_alias_marker, hub_runner, hub_show, principles_on_hub, render_alias, HubErr, Run,
    RELATED_SKILLS,
};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Options {
    pub repo_hooks: bool,
    pub claude_md: bool,
    pub global_skills: bool,
    pub skillstation: bool,
    pub sync_skills: bool,
    pub force_downgrade: bool,
    pub plugin_source: bool,
    /// 4cac0774: install the status display unless this run or the project
    /// opted out. Never gated on `repo_hooks` or `plugin_source` — a Claude
    /// plugin cannot supply a `statusLine`, so a plugin-first host gets the
    /// display only if onboarding writes it.
    pub statusline: bool,
    pub claude_settings: bool,
    pub runtime: String,
    pub design_packs: Option<Vec<String>>,
    pub current_exe: Option<PathBuf>,
}

pub struct ComputedPlan {
    pub plan: Vec<Value>,
    pub bee_version: Option<String>,
    pub rendered_block: String,
    pub rendered_gitignore_block: String,
    pub rendered_gitattributes_block: String,
    pub desired_managed: Value,
    pub skill_sync: SkillSync,
    pub alias_skips: Vec<Value>,
    pub links: Links,
    pub codex_hybrid: bool,
    pub worktree_migration: WorktreeMigration,
}

pub const HUB_SKILLS: [&str; 1] = ["bee-deploying"];

fn repo_claude_root() -> String {
    T::REPO_SKILL_TARGETS
        .iter()
        .find(|(kind, _)| *kind == "repo-claude")
        .map(|(_, segments)| segments.join("/"))
        .unwrap_or_default()
}

fn hub_needs_publish(run: Run, source_dir: &Path, id: &str) -> bool {
    let Ok(hub) = hub_show(run, id) else {
        return true;
    };
    if hub.status != "active" {
        return true;
    }
    let render = |buf: &[u8]| render_skill_bytes(buf, "claude");
    let mut staged = walk_skill_tree(source_dir, Some(&render)).files;
    let mut served = hub.files;
    staged.sort();
    served.sort();
    staged != served
}

fn publish_skillstation_items(
    engine: &Engine,
    run: Run,
    hub_mode: bool,
    design_packs: &[String],
) -> Vec<Value> {
    let root = repo_claude_root();
    let served = if hub_mode { principle_ids(engine, design_packs) } else { Vec::new() };
    HUB_SKILLS
        .iter()
        .filter(|skill| !served.iter().any(|(id, _)| id == *skill))
        .filter(|skill| engine.skills_root.join(skill).is_dir())
        .filter(|skill| hub_needs_publish(run, &engine.skills_root.join(skill), skill))
        .map(|skill| {
            json!({
                "action": "publish_skillstation",
                "skill": skill,
                "path": format!("{root}/{skill}"),
                "target": "skillstation",
            })
        })
        .collect()
}

fn principle_ids(engine: &Engine, design_packs: &[String]) -> Vec<(String, PathBuf)> {
    let engine_ids = super::render::list_bee_skill_entries(&engine.skills_root)
        .into_iter()
        .filter(|e| e.is_dir && !e.is_symlink && is_hub_served(&e.name))
        .map(|e| (e.name, engine.skills_root.clone()));
    let design_ids = super::render::list_bee_skill_entries(&engine.design_root)
        .into_iter()
        .filter(|e| e.is_dir && !e.is_symlink && design_picked(design_packs, &e.name))
        .map(|e| (e.name, engine.design_root.clone()));
    engine_ids.chain(design_ids).collect()
}

fn hub_alias_items(
    engine: &Engine,
    repo_root: &Path,
    design_packs: &[String],
    after_publish: bool,
    links: &mut Links,
    kept: &mut Vec<Value>,
) -> Vec<Value> {
    principle_ids(engine, design_packs)
        .into_iter()
        .filter(|(id, _)| !id.starts_with(PRINCIPLE_PREFIX))
        .filter_map(|(id, root)| {
            let source = std::fs::read(root.join(&id).join("SKILL.md")).ok()?;
            let rendered = String::from_utf8_lossy(&render_skill_bytes(&source, "claude")).to_string();
            let disable_model = frontmatter_disables_model(&rendered);
            let content =
                render_alias(&id, &frontmatter_description(&rendered).unwrap_or_default(), disable_model);
            let rel = format!(".claude/skills/{id}/SKILL.md");
            let current = read_text_if_exists(&join_rel(repo_root, &rel));
            if carries_alias_marker(&current, &id) {
                let dir = repo_root.join(".claude").join("skills").join(&id);
                if links.unchanged(&dir, &id, Some(&content)) {
                    links.adopt(&dir, &id);
                } else {
                    if !kept.iter().any(|k| k["target"] == "repo-claude" && k["skill"] == id) {
                        kept.push(kept_link_row(&dir, &id, "repo-claude"));
                    }
                    return None;
                }
            }
            if !after_publish && current == content {
                return None;
            }
            let mut item = json!({
                "action": "skillstation_alias",
                "skill": id,
                "path": rel,
                "content": content,
            });
            if after_publish {
                item["after_publish"] = json!(true);
            }
            Some(item)
        })
        .collect()
}

fn publish_principle_items(engine: &Engine, run: Run, design_packs: &[String]) -> Vec<Value> {
    let root = repo_claude_root();
    principle_ids(engine, design_packs)
        .into_iter()
        .filter(|(skill, source)| hub_needs_publish(run, &source.join(skill), skill))
        .map(|(skill, source)| {
            json!({
                "action": "publish_skillstation",
                "skill": skill,
                "path": format!("{root}/{skill}"),
                "target": "skillstation",
                "source": source.to_string_lossy(),
            })
        })
        .collect()
}

fn tracked_principles_are_hub(repo_root: &Path) -> bool {
    serde_json::from_str::<Value>(&read_text_if_exists(&repo_root.join(".bee").join("config.json")))
        .ok()
        .and_then(|c| c["skillstation"]["principles"].as_str().map(|m| m == "hub"))
        .unwrap_or(false)
}

fn set_principles_hub_items(repo_root: &Path) -> Vec<Value> {
    if tracked_principles_are_hub(repo_root) {
        return Vec::new();
    }
    vec![json!({"action": "set_principles_hub", "path": ".bee/config.json", "after_publish": true})]
}

fn principle_removal_items(engine: &Engine, design_packs: &[String]) -> Vec<Value> {
    principle_ids(engine, design_packs)
        .into_iter()
        .map(|(skill, _)| {
            json!({
                "action": "remove_skill",
                "skill": skill,
                "path": skill,
                "scope": "installed",
                "target": "repo-claude",
                "after_publish": true,
            })
        })
        .collect()
}

fn principles_served_by_hub(
    engine: &Engine,
    run: Run,
    design_packs: &[String],
) -> Result<bool, Unserved> {
    let ids = principle_ids(engine, design_packs);
    for (id, _) in &ids {
        match hub_show(run, id) {
            Ok(hub) if hub.status == "active" => {}
            Ok(hub) => {
                return Err(Unserved::Answered(format!("{id} is {} on the hub", hub.status)));
            }
            Err(HubErr::Missing) => {
                return Err(Unserved::Answered(format!("{id} is not on the hub")));
            }
            Err(HubErr::Skip(reason)) => return Err(Unserved::Unreadable(reason)),
        }
    }
    Ok(!ids.is_empty())
}

enum Unserved {
    Answered(String),
    Unreadable(String),
}

fn hub_layout_installed(repo_root: &Path, design_packs: &[String]) -> bool {
    let root = repo_root.join(".claude").join("skills");
    super::render::list_bee_skill_entries(&root).into_iter().any(|e| {
        e.is_dir
            && !e.is_symlink
            && (HUB_SERVED_SKILLS.contains(&e.name.as_str()) || design_picked(design_packs, &e.name))
            && carries_alias_marker(&read_text_if_exists(&root.join(&e.name).join("SKILL.md")), &e.name)
    })
}

fn rewrites_hub_layout(item: &Value, design_packs: &[String]) -> bool {
    matches!(item["action"].as_str(), Some("sync_skill" | "remove_skill"))
        && item["skill"]
            .as_str()
            .is_some_and(|s| is_hub_served(s) || design_picked(design_packs, s))
}

fn rewrites_kept_skill(item: &Value, kept: &[Value]) -> bool {
    let target = match item["action"].as_str() {
        Some("skillstation_alias") => "repo-claude",
        Some("remove_skill") => item["target"].as_str().unwrap_or(""),
        _ => return false,
    };
    kept.iter().any(|k| k["target"] == target && k["skill"] == item["skill"])
}

fn alias_skip(skill: &str, reason: &str) -> Value {
    json!({"skill": skill, "target": "skillstation-alias", "reason": reason})
}

fn skillstation_items(
    repo_root: &Path,
    run: Run,
    add_missing: bool,
    links: &mut Links,
) -> (Vec<Value>, Vec<Value>) {
    let mut items = Vec::new();
    let mut skips = Vec::new();
    for rel in RELATED_SKILLS.iter() {
        let id = rel.id;
        let hub = match hub_show(run, id) {
            Ok(hub) => hub,
            Err(HubErr::Skip(reason)) => {
                return (Vec::new(), vec![alias_skip("skillstation", &reason)]);
            }
            Err(HubErr::Missing) => {
                if add_missing {
                    items.push(json!({
                        "action": "skillstation_add",
                        "skill": id,
                        "path": format!("skillstation:{id}"),
                        "target": "skillstation",
                        "repo": rel.repo,
                        "source_path": rel.path,
                    }));
                }
                continue;
            }
        };
        if hub.status != "active" || !hub.disable_model {
            continue;
        }
        let dir = repo_root.join(".claude").join("skills").join(id);
        let dir_rel = format!(".claude/skills/{id}");
        let file = dir.join("SKILL.md");
        let content = render_alias(id, &hub.description, true);
        if let Some(st) = lstat_if_exists(&dir) {
            let current = read_text_if_exists(&file);
            if st.is_symlink || !carries_alias_marker(&current, id) {
                skips.push(alias_skip(
                    id,
                    &format!("{dir_rel} is not a skillstation alias - left unchanged"),
                ));
                continue;
            }
            if !links.unchanged(&dir, id, Some(&content)) {
                skips.push(kept_link_row(&dir, id, "skillstation-alias"));
                continue;
            }
            links.adopt(&dir, id);
            if current == content {
                continue;
            }
        }
        items.push(json!({
            "action": "skillstation_alias",
            "skill": id,
            "path": format!("{dir_rel}/SKILL.md"),
            "content": content,
        }));
    }
    (items, skips)
}

fn plan_item(action: &str, path: &str) -> Value {
    let mut m = Map::new();
    m.insert("action".into(), json!(action));
    m.insert("path".into(), json!(path));
    Value::Object(m)
}

// ── source enumeration ─────────────────────────────────────────────────────

/// listTemplateHelpers (l. 1794): top-level `*.mjs` in packages/bee, sorted.
pub fn list_template_helpers(engine: &Engine) -> Vec<String> {
    list_files_by_suffix(&engine.templates_dir, ".mjs")
}

/// listTemplateLibModules (l. 1826).
pub fn list_template_lib_modules(engine: &Engine) -> Vec<String> {
    list_files_by_suffix(&engine.templates_lib_dir, ".mjs")
}

/// listTemplatePrompts (l. 1871).
pub fn list_template_prompts(engine: &Engine) -> Vec<String> {
    list_files_by_suffix(&engine.templates_prompts_dir, ".md")
}

pub fn list_template_playbooks(engine: &Engine) -> Vec<String> {
    list_files_by_suffix(&engine.playbooks_dir, ".md")
}

/// listTemplateStatusline (l. 1882): every plain file, sorted.
pub fn list_template_statusline(engine: &Engine) -> Vec<String> {
    if !exists(&engine.templates_statusline_dir) {
        return Vec::new();
    }
    read_dir_sorted(&engine.templates_statusline_dir)
        .into_iter()
        .filter(|e| e.is_file)
        .map(|e| e.name)
        .collect()
}

/// opencode-support oc-13 (S5): the OpenCode guard plugin file(s) this
/// checkout ships at `.opencode/plugins/` — every plain `.ts` file, sorted.
/// Vendored into a host project the same "copy when missing or drifted" way
/// helpers/lib/prompts are, never through the rendered skill-tree pipeline
/// (that pipeline's `RENDER_RUNTIMES` deliberately excludes opencode — no
/// marketplace tree exists for it).
pub fn list_opencode_plugin_files(engine: &Engine) -> Vec<String> {
    if !exists(&engine.opencode_plugin_dir) {
        return Vec::new();
    }
    read_dir_sorted(&engine.opencode_plugin_dir)
        .into_iter()
        .filter(|e| e.is_file && e.name.ends_with(".ts"))
        .map(|e| e.name)
        .collect()
}

/// pi-support D1: the Pi guard extension file(s) this checkout ships at
/// `.pi/extensions/` — every plain `.ts` file, sorted. The exact shape of
/// `list_opencode_plugin_files` above, for the exact same reason: a
/// hand-written TypeScript belt is vendored "copy when missing or drifted",
/// never rendered by the skill-tree pipeline (which has no pi target).
pub fn list_pi_extension_files(engine: &Engine) -> Vec<String> {
    let guard_dir = engine.pi_extension_dir.join("bee-guard");
    if !exists(&guard_dir) {
        return Vec::new();
    }
    let mut out: Vec<String> = read_dir_sorted(&guard_dir)
        .into_iter()
        .filter(|e| e.is_file && !e.is_symlink && e.name.ends_with(".ts"))
        .map(|e| format!("bee-guard/{}", e.name))
        .collect();
    out.sort();
    out
}

fn list_files_by_suffix(dir: &Path, suffix: &str) -> Vec<String> {
    if !exists(dir) {
        return Vec::new();
    }
    let mut out: Vec<String> = read_dir_sorted(dir)
        .into_iter()
        .filter(|e| e.is_file && e.name.ends_with(suffix))
        .map(|e| e.name)
        .collect();
    out.sort();
    out
}

/// listSourceExpertise (l. 1848) — RECURSIVE. A guide may carry a
/// `<topic>/patterns/*.md` directory whose files it indexes with per-file
/// load triggers; a host that vendors only the top-level *.md gets an index
/// pointing at files it does not have. Names are POSIX-relative
/// ("tests/patterns/differential-testing.md") so every caller keeps treating
/// a name as the identity of ONE vendored guide.
pub fn list_source_expertise(engine: &Engine) -> Vec<String> {
    if !exists(&engine.expertise_dir) {
        return Vec::new();
    }
    let mut out = Vec::new();
    walk_md_tree(&engine.expertise_dir, "", &mut out);
    out.sort();
    out
}

/// The same recursive `*.md` enumeration applied to a VENDORED tree — the
/// stale-removal domain of section 3d (l. 3179).
pub fn list_vendored_expertise(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    walk_md_tree(dir, "", &mut out);
    out.sort();
    out
}

fn walk_md_tree(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    // Dirent typing never follows links, so a symlinked file or directory is
    // neither enumerated nor (later) unlinked.
    for entry in read_dir_sorted(dir) {
        let rel =
            if prefix.is_empty() { entry.name.clone() } else { format!("{prefix}/{}", entry.name) };
        if entry.is_dir {
            walk_md_tree(&dir.join(&entry.name), &rel, out);
        } else if entry.is_file && entry.name.ends_with(".md") {
            out.push(rel);
        }
    }
}

/// listPluginHooks (l. 2070): HOOK_FILENAMES order, filtered by existence.
pub fn list_plugin_hooks(engine: &Engine) -> Vec<String> {
    if !exists(&engine.plugin_hooks_dir) {
        return Vec::new();
    }
    T::HOOK_FILENAMES
        .iter()
        .filter(|name| exists(&engine.plugin_hooks_dir.join(name)))
        .map(|n| (*n).to_string())
        .collect()
}

// ── the managed ledger ─────────────────────────────────────────────────────

/// buildHookVersions (l. 3397): shared by managed.repo_hooks and
/// managed.codex_hooks so the two can never drift.
fn build_hook_versions(engine: &Engine) -> Value {
    let mut hooks = Map::new();
    for name in list_plugin_hooks(engine) {
        let h = hash_file(&engine.plugin_hooks_dir.join(&name)).unwrap_or_default();
        hooks.insert(name, json!(h));
    }
    hooks.insert(".codex/hooks.json".into(), json!(sha256_str(&hw::codex_hook_entries_json())));
    Value::Object(hooks)
}

/// Every managed-ledger group, paired with the HOST directory whose contents
/// it fingerprints — i.e. every tree whose hand-edit makes `.bee/onboarding.json`
/// a lie until onboarding re-runs. The hash-a-string groups (`agents_block`,
/// `gitignore_block`, `gitattributes_block`) carry `None`: they cover rendered
/// blocks inside AGENTS.md / .gitignore / .gitattributes, not a directory, and a
/// hand-edit of those is caught by onboarding's own block comparison rather
/// than by a path-scoped obligation.
///
/// `ledger_covered_roots()` projects this to the directory set that
/// `verbs/cells.rs`'s regen obligation guards.
///
/// R6 CUTOVER. That obligation used to derive the same set by PARSING
/// `scripts/ledger_parity.mjs` for its `checkGroup(managed.X, "<relDir>")`
/// calls. Parsing a second implementation was the only way to get decision D2's
/// property — the scope is DERIVED from the thing it guards, never pasted next
/// to it. The script is deleted (its runtime check now lives natively in
/// `verbs/status_full.rs`'s `compute_runtime_drift`, which runs on EVERY
/// `bee status` rather than only when someone remembers to invoke a script), so
/// the table is SHARED from the module that builds the ledger instead of
/// re-read from a copy of it: the same property with one fewer implementation.
///
/// `every_managed_group_is_classified` pins this table against
/// `build_managed_versions`, so adding a group without classifying it fails a
/// test rather than silently escaping the regen obligation.
const LEDGER_GROUPS: &[(&str, Option<&str>)] = &[
    ("agents_block", None),
    ("gitignore_block", None),
    ("gitattributes_block", None),
    ("helpers", Some(".bee/bin")),
    ("lib", Some(".bee/bin/lib")),
    ("expertise", Some(".bee/expertise")),
    ("prompts", Some(".bee/bin/prompts")),
    ("leader", Some(".bee/LEADER.md")),
    ("playbooks", Some(".bee/playbooks")),
    ("repo_hooks", Some(".bee/bin/hooks")),
    ("codex_hooks", Some(".bee/bin/hooks")),
    ("statusline", Some(".bee/bin/statusline")),
];

pub(crate) fn ledger_covered_roots() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for (_, dir) in LEDGER_GROUPS {
        if let Some(d) = dir
            && !out.contains(d) {
                out.push(d);
            }
    }
    out
}

/// buildManagedVersions (l. 3408).
pub fn build_managed_versions(
    engine: &Engine,
    rendered_block: &str,
    rendered_gitignore_block: &str,
    rendered_gitattributes_block: &str,
    repo_hooks: bool,
    statusline: bool,
    codex_hybrid: bool,
) -> Value {
    let hash_map = |dir: &Path, names: Vec<String>| -> Value {
        let mut m = Map::new();
        for name in names {
            m.insert(name.clone(), json!(hash_file(&join_rel(dir, &name)).unwrap_or_default()));
        }
        Value::Object(m)
    };
    let mut managed = Map::new();
    managed.insert("agents_block".into(), json!(sha256_str(rendered_block)));
    managed.insert("gitignore_block".into(), json!(sha256_str(rendered_gitignore_block)));
    managed
        .insert("gitattributes_block".into(), json!(sha256_str(rendered_gitattributes_block)));
    managed.insert(
        "helpers".into(),
        hash_map(&engine.templates_dir, list_template_helpers(engine)),
    );
    managed
        .insert("lib".into(), hash_map(&engine.templates_lib_dir, list_template_lib_modules(engine)));
    managed
        .insert("expertise".into(), hash_map(&engine.expertise_dir, list_source_expertise(engine)));
    managed.insert(
        "prompts".into(),
        hash_map(&engine.templates_prompts_dir, list_template_prompts(engine)),
    );
    managed.insert(
        "leader".into(),
        json!({ "LEADER.md": hash_file(&engine.leader_template).unwrap_or_default() }),
    );
    managed.insert(
        "playbooks".into(),
        hash_map(&engine.playbooks_dir, list_template_playbooks(engine)),
    );
    if repo_hooks {
        managed.insert("repo_hooks".into(), build_hook_versions(engine));
    }
    if codex_hybrid {
        // Advisor R5: a DISTINCT key from repo_hooks.
        managed.insert("codex_hooks".into(), build_hook_versions(engine));
    }
    if statusline {
        let mut pair = Map::new();
        for name in list_template_statusline(engine) {
            let h = hash_file(&engine.templates_statusline_dir.join(&name)).unwrap_or_default();
            pair.insert(name, json!(h));
        }
        managed.insert("statusline".into(), Value::Object(pair));
    }
    Value::Object(managed)
}

/// JS `x || fallback`.
fn js_or(v: Option<&Value>, fallback: Value) -> Value {
    match v {
        Some(Value::Null) | None => fallback,
        Some(Value::Bool(false)) => fallback,
        Some(Value::String(s)) if s.is_empty() => fallback,
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => fallback,
        Some(other) => other.clone(),
    }
}

/// subsetManaged (l. 3476): compare only the parts THIS run manages. Note
/// (faithful to the original): `prompts` is deliberately NOT part of the
/// subset, so a prompt-only change never flips onboarding drift on its own.
pub fn subset_managed(
    managed: Option<&Value>,
    repo_hooks: bool,
    statusline: bool,
    codex_hybrid: bool,
) -> Value {
    let src = managed.filter(|m| m.is_object());
    let get = |k: &str| src.and_then(|m| m.get(k));
    let mut out = Map::new();
    out.insert("agents_block".into(), js_or(get("agents_block"), Value::Null));
    out.insert("gitignore_block".into(), js_or(get("gitignore_block"), Value::Null));
    out.insert(
        "gitattributes_block".into(),
        js_or(get("gitattributes_block"), Value::Null),
    );
    out.insert("helpers".into(), js_or(get("helpers"), json!({})));
    out.insert("lib".into(), js_or(get("lib"), json!({})));
    out.insert("expertise".into(), js_or(get("expertise"), json!({})));
    if repo_hooks {
        out.insert("repo_hooks".into(), js_or(get("repo_hooks"), json!({})));
    }
    if codex_hybrid {
        out.insert("codex_hooks".into(), js_or(get("codex_hooks"), json!({})));
    }
    if statusline {
        out.insert("statusline".into(), js_or(get("statusline"), json!({})));
    }
    Value::Object(out)
}

/// coreChangesNeeded (l. 3389): the legacy-global refresh never drives
/// up_to_date/changes_needed.
pub fn core_changes_needed(plan: &[Value]) -> bool {
    plan.iter().any(|i| {
        i["action"] != "refresh_legacy_global_skill" && i["action"] != "blocked_verify_skill"
    })
}

// ── .bee/verify/ → every runtime skill home (verification-ships-to-hosts D3) ──
//
// `.bee/verify/<name>/` is SOURCE, and it belongs to the HOST repo: it is a
// `verify-<app>` skill an agent generated with `bee-verifying`, driving that
// repo's real product. Every runtime skill home gets a rendered copy, so ONE
// generation reaches Claude, Codex and OpenCode alike instead of the agent
// hand-writing three duplicates that drift on a teammate's fresh clone.
//
// This path CREATES and it UPDATES. It never removes anything, ever — there is
// no removal item, no removal verb and no removal code path anywhere in it,
// and that is the whole design (plan.md, "Render, never prune"). The `bee-*`
// sync may prune a target directory absent from source because bee MINTS those
// names and nobody else does; `verify-` is a generic English word whose source
// lives in the mutable host repo. Inheriting the mechanism without that
// ownership axiom would inherit only the deletions: a host-authored
// `verify-payments/` would vanish during a routine `bee onboard --apply`, with
// no trash and no journal. Staleness is owned instead by `bee-verify-upkeep`
// (D1), an agent pass running in a git working tree, where a removal is
// visible, reviewable and committable.
//
// It is also strictly ADDITIVE to bee's own skill sync (section 7): a missing,
// empty, unreadable or refused `.bee/verify/` yields zero items and blocks
// nothing, and a malformed host-authored SKILL.md reports only its own item —
// never the whole-tree `blocked_render` refusal `compute_skill_sync` raises
// for the engine's own tree. Host bytes must not be able to stop bee
// installing itself.

/// The `(kind, target root, POSIX relative root)` triple for every runtime
/// skill home, resolved from `REPO_SKILL_TARGETS` — never a hand-written list,
/// so a fourth runtime joins that table and this path follows for free.
pub fn verify_render_targets(repo_root: &Path) -> Vec<(&'static str, PathBuf, String)> {
    T::REPO_SKILL_TARGETS
        .iter()
        .map(|(kind, segments)| {
            let mut p = repo_root.to_path_buf();
            for s in *segments {
                p.push(s);
            }
            (*kind, p, segments.join("/"))
        })
        .collect()
}

/// `<repo>/.bee/verify` — the one source root this path reads.
pub fn verify_source_root(repo_root: &Path) -> PathBuf {
    repo_root.join(".bee").join("verify")
}

/// Root preflight, shared by the planner and the apply arm so the two can
/// never disagree: `Some(reason)` refuses the WHOLE root with zero items and
/// zero writes.
///
/// Absent is not an error — it is the common case, every repo that never
/// generated a verification skill. A symlinked root is refused because
/// rendering through it would write into a tree bee never resolved, and a root
/// resolving onto (or containing, or contained by) a runtime skill home is
/// refused because source and target would be the same tree.
pub fn verify_root_refusal(repo_root: &Path) -> Option<String> {
    let source_root = verify_source_root(repo_root);
    let Some(st) = lstat_if_exists(&source_root) else {
        return Some(".bee/verify is absent - nothing to render".into());
    };
    if st.is_symlink {
        return Some(".bee/verify is a symlink - refused, never followed or written through".into());
    }
    if !st.is_dir {
        return Some(".bee/verify is not a directory - refused, nothing rendered".into());
    }
    let real_source = realpath(&source_root).unwrap_or_else(|| source_root.clone());
    for (_, target_root, rel_root) in verify_render_targets(repo_root) {
        let real_target = realpath(&target_root).unwrap_or(target_root);
        if real_source == real_target
            || is_under(&real_source, &real_target)
            || is_under(&real_target, &real_source)
        {
            return Some(format!(
                ".bee/verify resolves onto {rel_root} - refused, a skill home is never its own source"
            ));
        }
    }
    None
}

/// Per-skill marker grammar, checked against the HOST's bytes. Errors are
/// reported for this entry alone; they never reach the tree-wide refusal.
pub fn verify_marker_errors(source_dir: &Path) -> Vec<String> {
    let mut errors = Vec::new();
    let walk = walk_skill_tree(source_dir, None);
    if walk.blocked.is_some() {
        return errors; // the symlink policy answers this one, not the grammar
    }
    for (rel, _) in &walk.files {
        let Ok(buf) = std::fs::read(join_rel(source_dir, rel)) else { continue };
        if !super::render::buf_has_marker_bytes(&buf) {
            continue;
        }
        for e in validate_skill_markers(&String::from_utf8_lossy(&buf)) {
            errors.push(format!("{rel}: {e}"));
        }
    }
    errors
}

/// Drift, measured the copy-only way: every SOURCE file must be present in the
/// target with the rendered bytes, and every source directory must exist. A
/// file the target carries and the source does not is NOT drift — nothing
/// prunes it, so reporting it would plan a write that changes nothing and
/// break idempotence.
fn verify_skill_drifted(source_walk: &Walk, target_walk: &Walk) -> bool {
    source_walk.files.iter().any(|(rel, hash)| target_walk.file_hash(rel) != Some(hash.as_str()))
        || source_walk.dirs.iter().any(|d| !target_walk.dirs.contains(d))
}

fn verify_record(repo_root: &Path) -> Option<Map<String, Value>> {
    read_json_if_exists(&repo_root.join(".bee").join("onboarding.json"))?
        .get("managed")?
        .get("verify_skills")?
        .as_object()
        .cloned()
}

fn mtime_of(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

fn verify_host_edit(
    source_dir: &Path,
    target_dir: &Path,
    source_walk: &Walk,
    target_walk: &Walk,
    record: Option<&Value>,
) -> Option<String> {
    let record = record.and_then(Value::as_object);
    for (rel, source_hash) in &source_walk.files {
        let Some(installed_hash) = target_walk.file_hash(rel) else {
            continue;
        };
        if installed_hash == source_hash {
            continue;
        }
        match record.and_then(|r| r.get(rel)).and_then(Value::as_str) {
            Some(written) => {
                if written != installed_hash {
                    return Some(rel.clone());
                }
            }
            None => {
                let (Some(installed), Some(source)) =
                    (mtime_of(&join_rel(target_dir, rel)), mtime_of(&join_rel(source_dir, rel)))
                else {
                    continue;
                };
                let Some(gap) = installed.duration_since(source).ok() else {
                    continue;
                };
                if gap > std::time::Duration::from_secs(2) {
                    return Some(rel.clone());
                }
            }
        }
    }
    None
}

fn verify_item(action: &str, skill: &str, path: &str, scope: &str, target: &str) -> Value {
    let mut m = Map::new();
    m.insert("action".into(), json!(action));
    m.insert("skill".into(), json!(skill));
    m.insert("path".into(), json!(path));
    m.insert("scope".into(), json!(scope));
    m.insert("target".into(), json!(target));
    Value::Object(m)
}

fn verify_blocked_item(skill: &str, path: &str, scope: &str, target: &str, reason: String) -> Value {
    let mut v = verify_item("blocked_verify_skill", skill, path, scope, target);
    v.as_object_mut().unwrap().insert("reason".into(), json!(reason));
    v
}

/// The copy-only planner: one `copy_verify_skill` item per (source entry,
/// runtime home) pair that is missing or drifted, and never a removal of any
/// kind.
pub fn compute_verify_skill_items(repo_root: &Path) -> Vec<Value> {
    let mut items: Vec<Value> = Vec::new();
    if verify_root_refusal(repo_root).is_some() {
        return items; // silent by design: bee's own sync is untouched
    }
    let source_root = verify_source_root(repo_root);
    // An UNREADABLE root reads as zero entries, not as an error that stops
    // onboarding: `read_dir_sorted_checked` separates "cannot open" from
    // "opened and empty" so a permission-denied directory cannot be mistaken
    // for a directory whose skills were all deleted.
    let Ok(entries) = read_dir_sorted_checked(&source_root) else {
        return items;
    };
    let targets = verify_render_targets(repo_root);
    let recorded = verify_record(repo_root);
    for entry in entries {
        // Enumeration is the WHOLE root, deliberately not
        // `list_bee_skill_entries` — that helper filters on the `bee-` prefix,
        // which is bee's own deletion domain and says nothing about a host's
        // generated skill. Here the containing directory IS the namespace.
        if entry.is_symlink || !entry.is_dir {
            continue; // never followed; a stray file is not a skill directory
        }
        let name = &entry.name;
        let source_dir = source_root.join(name);
        let source_rel = format!(".bee/verify/{name}");
        if let Some(b) = walk_skill_tree(&source_dir, None).blocked {
            items.push(verify_blocked_item(
                name,
                &format!("{source_rel}/{}", b.path),
                "source",
                "source",
                format!("source {source_rel} contains a {} at {} - skipped", b.reason, b.path),
            ));
            continue;
        }
        let marker_errors = verify_marker_errors(&source_dir);
        if !marker_errors.is_empty() {
            items.push(verify_blocked_item(
                name,
                &source_rel,
                "source",
                "source",
                format!(
                    "source {source_rel} has malformed bee:only markers - skipped, nothing rendered: {}",
                    marker_errors.join("; ")
                ),
            ));
            continue;
        }
        for (kind, target_root, rel_root) in &targets {
            let runtime = runtime_for_target_kind(kind);
            let render = |buf: &[u8]| render_skill_bytes(buf, runtime);
            let source_walk = walk_skill_tree(&source_dir, Some(&render));
            let target_dir = target_root.join(name);
            let rel = format!("{rel_root}/{name}");
            match lstat_if_exists(&target_dir) {
                None => items.push(verify_item("copy_verify_skill", name, &rel, "installed", kind)),
                Some(st) if st.is_symlink => items.push(verify_blocked_item(
                    name,
                    &rel,
                    "installed",
                    kind,
                    format!("installed {rel} is a symlink (plausibly a live checkout) - skipped, never written through"),
                )),
                Some(st) if !st.is_dir => items.push(verify_blocked_item(
                    name,
                    &rel,
                    "installed",
                    kind,
                    format!("installed {rel} is not a directory - skipped, never removed"),
                )),
                Some(_) => {
                    let target_walk = walk_skill_tree(&target_dir, None);
                    if let Some(b) = &target_walk.blocked {
                        items.push(verify_blocked_item(
                            name,
                            &format!("{rel}/{}", b.path),
                            "installed",
                            kind,
                            format!(
                                "installed {rel} contains a {} at {} - skipped, nothing inside it written",
                                b.reason, b.path
                            ),
                        ));
                        continue;
                    }
                    if !verify_skill_drifted(&source_walk, &target_walk) {
                        continue;
                    }
                    let host_edit = verify_host_edit(
                        &source_dir,
                        &target_dir,
                        &source_walk,
                        &target_walk,
                        recorded.as_ref().and_then(|r| r.get(&rel)),
                    );
                    match host_edit {
                        None => {
                            items.push(verify_item("copy_verify_skill", name, &rel, "installed", kind))
                        }
                        Some(file) => items.push(verify_blocked_item(
                            name,
                            &rel,
                            "installed",
                            kind,
                            format!(
                                "installed {rel} has edits bee did not write ({file}) - skipped, never overwritten. FIX: copy the edits into .bee/verify/{name}, then re-run bee onboard --apply"
                            ),
                        )),
                    }
                }
            }
        }
    }
    items
}

// ── computePlan ────────────────────────────────────────────────────────────

/// host-packaging-gaps D2: the roster key (`team`, or the legacy `models`)
/// that should gain the default Pi table, or None. None when: the offer is
/// already recorded (a deleted table stays deleted); the tracked config is
/// absent, unparseable or not an object; it has neither a `team` nor a
/// `models` object (named narrowing: nothing to extend); or the MERGED view
/// (config.local.json overlay included) already has `team.pi`. `team` wins
/// over `models`, as fold_team_key does.
struct RosterSource {
    path: &'static str,
    table: &'static str,
    object: Map<String, Value>,
}

fn roster_source(repo_root: &Path) -> Option<RosterSource> {
    let bee = repo_root.join(".bee");
    if let Some(Value::Object(object)) = read_json_if_exists(&bee.join("team.json"))
        && object.get("team").is_some_and(Value::is_object)
    {
        return Some(RosterSource { path: ".bee/team.json", table: "team", object });
    }
    let Value::Object(object) = read_json_if_exists(&bee.join("config.json"))? else {
        return None;
    };
    let table = roster_table(&object)?;
    Some(RosterSource { path: ".bee/config.json", table, object })
}

fn pi_team_target(repo_root: &Path, onboarding: Option<&Value>) -> Option<RosterSource> {
    if onboarding.and_then(|o| o.get(T::PI_TEAM_OFFERED_KEY)) == Some(&Value::Bool(true)) {
        return None;
    }
    let source = roster_source(repo_root)?;
    let merged = crate::state::read_config_raw(repo_root);
    if merged.get("team").and_then(|t| t.get("pi")).is_some() {
        return None;
    }
    Some(source)
}

fn roster_table(tracked: &Map<String, Value>) -> Option<&'static str> {
    match tracked.get("team") {
        Some(team) => team.is_object().then_some("team"),
        None => tracked.get("models").filter(|m| m.is_object()).map(|_| "models"),
    }
}

fn design_role_target(repo_root: &Path, onboarding: Option<&Value>) -> Option<(RosterSource, Vec<String>)> {
    if onboarding.and_then(|o| o.get(T::DESIGN_ROLE_OFFERED_KEY)) == Some(&Value::Bool(true)) {
        return None;
    }
    let source = roster_source(repo_root)?;
    let merged = crate::state::read_config_raw(repo_root);
    let runtimes: Vec<String> = T::default_config()["team"]
        .as_object()?
        .iter()
        .filter(|(runtime, roles)| {
            roles.get("design").is_some()
                && source.object.get(source.table).and_then(|t| t.get(runtime.as_str())).is_some_and(Value::is_object)
                && merged
                    .get("team")
                    .and_then(|t| t.get(runtime.as_str()))
                    .and_then(|r| r.get("design"))
                    .is_none()
        })
        .map(|(runtime, _)| runtime.clone())
        .collect();
    (!runtimes.is_empty()).then_some((source, runtimes))
}

fn known_design_packs(recorded: Option<&Value>) -> Vec<String> {
    let named = recorded.and_then(Value::as_array);
    T::DESIGN_PACKS
        .iter()
        .filter(|p| named.is_some_and(|a| a.iter().any(|v| v == **p)))
        .map(|p| p.to_string())
        .collect()
}

fn files_have_same_bytes(p1: &Path, p2: &Path) -> bool {
    let Ok(m1) = p1.metadata() else { return false };
    let Ok(m2) = p2.metadata() else { return false };
    if m1.len() != m2.len() {
        return false;
    }
    let Ok(b1) = std::fs::read(p1) else { return false };
    let Ok(b2) = std::fs::read(p2) else { return false };
    b1 == b2
}

fn hooks_expect_binary(repo_root: &Path, opts: &Options, codex_hybrid: bool) -> bool {
    if opts.repo_hooks || (codex_hybrid && !hw::repo_owns_hook_catalog(repo_root)) {
        return true;
    }
    if notices::has_repo_hooks_recorded(repo_root) {
        return true;
    }
    let claude_settings = repo_root.join(".claude").join("settings.json");
    if let Ok(text) = std::fs::read_to_string(&claude_settings)
        && text.contains(".bee/bin/bee") {
            return true;
        }
    let codex_hooks = repo_root.join(".codex").join("hooks.json");
    if let Ok(text) = std::fs::read_to_string(&codex_hooks)
        && text.contains(".bee/bin/bee") {
            return true;
        }
    let hooks_dir = repo_root.join(".bee").join("bin").join("hooks");
    if hooks_dir.is_dir()
        && let Ok(entries) = std::fs::read_dir(&hooks_dir)
            && entries.filter_map(|e| e.ok()).any(|e| e.path().is_file()) {
                return true;
            }
    if let Ok(text) = std::fs::read_to_string(repo_root.join(".bee").join("onboarding.json"))
        && let Ok(v) = serde_json::from_str::<Value>(&text)
            && let Some(m) = v.get("managed")
                && (m.get("repo_hooks").and_then(Value::as_object).is_some_and(|o| !o.is_empty())
                    || m.get("codex_hooks").and_then(Value::as_object).is_some_and(|o| !o.is_empty()))
                {
                    return true;
                }
    false
}

pub fn compute_plan(engine: &Engine, repo_root: &Path, opts: &Options) -> ComputedPlan {
    let mut plan: Vec<Value> = Vec::new();
    let codex_hybrid = opts.plugin_source && hw::runtime_covers_codex(&opts.runtime);

    // 4cac0774: ONE value per run, meaning "bee owns this host's status entry".
    // It gates stage 3b, the settings write in stage 5c, AND the managed
    // manifest — computed once, on purpose. Feeding the manifest the PRE-apply
    // `statusline_opt_in` instead would leave a freshly written host with an
    // entry but no recorded hashes, so the post-apply recheck would report
    // `changes_needed` for ever and `scripts/install.sh` would fail the install.
    let statusline_settings_absent = hw::statusline_settings_absent(repo_root);
    let statusline =
        opts.statusline && (hw::statusline_opt_in(repo_root) || statusline_settings_absent);

    // 0. worktree-local coordination migration (msn-18d).
    let worktree_migration = detect_worktree_migration(repo_root);
    if worktree_migration.applicable
        && worktree_migration.conflicts.is_empty()
        && !worktree_migration.records.is_empty()
    {
        let mut m = Map::new();
        m.insert("action".into(), json!("migrate_worktree_records"));
        m.insert("path".into(), json!(".bee/ (worktree-local coordination stores)"));
        m.insert("count".into(), json!(worktree_migration.records.len()));
        plan.push(Value::Object(m));
    }

    let release_identity = read_source_release_identity(engine);
    if release_identity.blocked.is_some() {
        return ComputedPlan {
            plan,
            bee_version: None,
            rendered_block: String::new(),
            rendered_gitignore_block: String::new(),
            rendered_gitattributes_block: String::new(),
            desired_managed: json!({}),
            skill_sync: blocked_source_identity_skill_sync(
                engine,
                repo_root,
                opts.sync_skills,
                opts.global_skills,
                &release_identity,
            ),
            alias_skips: Vec::new(),
            links: Links::default(),
            codex_hybrid,
            worktree_migration,
        };
    }
    let bee_version = release_identity.version.clone();
    let rendered_block = render_agents_block(
        &engine.agents_block_template,
        host_shell_is_powershell(repo_root).then_some(engine.agents_windows_template.as_path()),
    );
    let rendered_gitignore_block = render_gitignore_block();
    let rendered_gitattributes_block = render_gitattributes_block();

    // 1. AGENTS.md BEE block
    let agents_path = repo_root.join("AGENTS.md");
    let agents_text = read_text_if_exists(&agents_path);
    if agents_text.trim().is_empty() {
        plan.push(plan_item("create_agents_block", "AGENTS.md"));
    } else if !agents_block_present(&agents_text) {
        plan.push(plan_item("append_agents_block", "AGENTS.md"));
    } else if extract_agents_block(&agents_text).as_deref() != Some(rendered_block.as_str()) {
        plan.push(plan_item("update_agents_block", "AGENTS.md"));
    }

    // 1b. minimal header proposal (decision D4, propose-only)
    if !has_prose_outside_block(&agents_text) {
        plan.push(plan_item("propose_agents_header", "AGENTS.md"));
    }

    // 2. runtime files (create-if-missing only)
    let config_present = exists(&join_rel(repo_root, ".bee/config.json"));
    for rel in [
        ".bee/state.json",
        ".bee/config.json",
        ".bee/team.json",
        ".bee/reservations.json",
        ".bee/decisions.jsonl",
        ".bee/backlog.jsonl",
        // config-sample-herding D3: the annotated sample, embedded at
        // compile time (templates.rs::CONFIG_SAMPLE_JSON) so a fresh repo
        // gets full documentation without visiting the bee repo.
        ".bee/config-sample.json",
    ] {
        if rel == ".bee/team.json"
            && (config_present || T::seed_files(repo_root).1.is_none())
        {
            continue;
        }
        if !exists(&join_rel(repo_root, rel)) {
            plan.push(plan_item("create_runtime_file", rel));
        }
    }
    for rel_dir in [".bee/cells", ".bee/logs"] {
        if !exists(&join_rel(repo_root, rel_dir)) {
            plan.push(plan_item("create_dir", rel_dir));
        }
    }

    let onboarding = read_json_if_exists(&repo_root.join(".bee").join("onboarding.json"));
    let recorded_packs = read_json_if_exists(&repo_root.join(".bee").join("config.json"))
        .and_then(|c| c.get("design")?.get("packs").cloned());
    let design_packs =
        opts.design_packs.clone().unwrap_or_else(|| known_design_packs(recorded_packs.as_ref()));

    // 2b. host-packaging-gaps D2: offer the Pi role table ONCE to an existing
    // config that lacks it — the only step that edits a present config.json.
    if let Some(source) = pi_team_target(repo_root, onboarding.as_ref()) {
        let mut m = Map::new();
        m.insert("action".into(), json!("add_pi_team"));
        m.insert("path".into(), json!(source.path));
        m.insert("table".into(), json!(source.table));
        plan.push(Value::Object(m));
    }
    if let Some((source, runtimes)) = design_role_target(repo_root, onboarding.as_ref()) {
        let mut m = Map::new();
        m.insert("action".into(), json!("add_design_role"));
        m.insert("path".into(), json!(source.path));
        m.insert("table".into(), json!(source.table));
        m.insert("runtimes".into(), json!(runtimes));
        plan.push(Value::Object(m));
    }
    if let Some(packs) = &opts.design_packs {
        let wanted = if packs.is_empty() { json!("none") } else { json!(packs) };
        if recorded_packs.as_ref() != Some(&wanted) {
            let mut m = Map::new();
            m.insert("action".into(), json!("set_design_packs"));
            m.insert("path".into(), json!(".bee/config.json"));
            m.insert("packs".into(), wanted);
            plan.push(Value::Object(m));
        }
    }

    // 3. vendored helpers + lib (copy when missing or drifted)
    for name in list_template_helpers(engine) {
        let source = read_text_if_exists(&engine.templates_dir.join(&name));
        let target = repo_root.join(".bee").join("bin").join(&name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_helper", &format!(".bee/bin/{name}")));
        }
    }
    // 3a. retired helper shims (D2) — the NAMED list.
    for name in T::RETIRED_HELPERS {
        if exists(&repo_root.join(".bee").join("bin").join(name)) {
            plan.push(plan_item("remove_helper", &format!(".bee/bin/{name}")));
        }
    }
    // 3b. STALE helpers, derived from the ledger diff (R6 cutover — new).
    //
    // The named list above only ever covered helpers retired ONE AT A TIME by
    // a decision that also added them to RETIRED_HELPERS. The R6 cutover
    // retires `bee.mjs` — the Node CLI entrypoint — by deleting the whole
    // source tree, and nothing adds it to a list. Without this, every host
    // that ever onboarded keeps `.bee/bin/bee.mjs` forever: a dispatcher whose
    // entire `lib/` closure `remove_lib` is about to delete out from under it,
    // still sitting at the path AGENTS.md tells agents to invoke
    // (`.bee/bin/bee …`). A half-working entrypoint is worse than a missing
    // one, so it is derived exactly the way 3c derives `remove_lib`: the
    // previous ledger's key set minus the current source's, intersected with
    // what is actually on disk.
    let current_helper_names = list_template_helpers(engine);
    let previous_helper_names: Vec<String> = onboarding
        .as_ref()
        .and_then(|o| o.get("managed"))
        .and_then(|m| m.get("helpers"))
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    for name in previous_helper_names {
        if T::RETIRED_HELPERS.contains(&name.as_str()) {
            continue; // already planned by 3a — never plan the same unlink twice
        }
        if name.contains('/') || name.contains('\\') {
            continue; // helpers are flat files directly under .bee/bin
        }
        if !current_helper_names.contains(&name)
            && exists(&repo_root.join(".bee").join("bin").join(&name))
        {
            plan.push(plan_item("remove_helper", &format!(".bee/bin/{name}")));
        }
    }
    let current_lib_names = list_template_lib_modules(engine);
    for name in &current_lib_names {
        let source = read_text_if_exists(&engine.templates_lib_dir.join(name));
        let target = repo_root.join(".bee").join("bin").join("lib").join(name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_lib", &format!(".bee/bin/lib/{name}")));
        }
    }
    // 3c. retired lib modules — derived from the ledger diff, not a list.
    let previous_lib_names: Vec<String> = onboarding
        .as_ref()
        .and_then(|o| o.get("managed"))
        .and_then(|m| m.get("lib"))
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    for name in previous_lib_names {
        if !current_lib_names.contains(&name)
            && exists(&repo_root.join(".bee").join("bin").join("lib").join(&name))
        {
            plan.push(plan_item("remove_lib", &format!(".bee/bin/lib/{name}")));
        }
    }

    // 3d. vendored expertise guides — recursive on both sides.
    let current_expertise_names = list_source_expertise(engine);
    for name in &current_expertise_names {
        let source = read_text_if_exists(&join_rel(&engine.expertise_dir, name));
        let target = join_rel(&repo_root.join(".bee").join("expertise"), name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_expertise", &format!(".bee/expertise/{name}")));
        }
    }
    if exists(&engine.expertise_dir) {
        let expertise_target_dir = repo_root.join(".bee").join("expertise");
        let mut stale: Vec<String> = if exists(&expertise_target_dir) {
            list_vendored_expertise(&expertise_target_dir)
                .into_iter()
                .filter(|name| !current_expertise_names.contains(name))
                .collect()
        } else {
            Vec::new()
        };
        stale.sort();
        for name in stale {
            plan.push(plan_item("remove_expertise", &format!(".bee/expertise/{name}")));
        }
    }

    // 3e. vendored prompt files (prompt-files spec §1)
    let current_prompt_names = list_template_prompts(engine);
    for name in &current_prompt_names {
        let source = read_text_if_exists(&engine.templates_prompts_dir.join(name));
        let target = repo_root.join(".bee").join("bin").join("prompts").join(name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_prompt", &format!(".bee/bin/prompts/{name}")));
        }
    }
    if exists(&engine.templates_prompts_dir) {
        let prompts_target_dir = repo_root.join(".bee").join("bin").join("prompts");
        let mut stale: Vec<String> = if exists(&prompts_target_dir) {
            read_dir_sorted(&prompts_target_dir)
                .into_iter()
                .filter(|e| e.is_file && e.name.ends_with(".md") && !current_prompt_names.contains(&e.name))
                .map(|e| e.name)
                .collect()
        } else {
            Vec::new()
        };
        stale.sort();
        for name in stale {
            plan.push(plan_item("remove_prompt", &format!(".bee/bin/prompts/{name}")));
        }
    }

    let leader_source = read_text_if_exists(&engine.leader_template);
    if exists(&engine.leader_template)
        && read_text_if_exists(&repo_root.join(".bee").join("LEADER.md")) != leader_source
    {
        plan.push(plan_item("copy_leader", ".bee/LEADER.md"));
    }
    let current_playbook_names = list_template_playbooks(engine);
    for name in &current_playbook_names {
        let source = read_text_if_exists(&engine.playbooks_dir.join(name));
        let target = repo_root.join(".bee").join("playbooks").join(name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_playbook", &format!(".bee/playbooks/{name}")));
        }
    }
    if exists(&engine.playbooks_dir) {
        let playbooks_target_dir = repo_root.join(".bee").join("playbooks");
        let mut stale: Vec<String> = if exists(&playbooks_target_dir) {
            read_dir_sorted(&playbooks_target_dir)
                .into_iter()
                .filter(|e| {
                    e.is_file && e.name.ends_with(".md") && !current_playbook_names.contains(&e.name)
                })
                .map(|e| e.name)
                .collect()
        } else {
            Vec::new()
        };
        stale.sort();
        for name in stale {
            plan.push(plan_item("remove_playbook", &format!(".bee/playbooks/{name}")));
        }
    }

    // 3b. statusline script (default sync — 4cac0774)
    if statusline {
        for name in list_template_statusline(engine) {
            let source = read_text_if_exists(&engine.templates_statusline_dir.join(&name));
            let target = repo_root.join(".claude").join(&name);
            if read_text_if_exists(&target) != source {
                plan.push(plan_item("copy_statusline", &format!(".claude/{name}")));
            }
        }
    }

    // 3f. OpenCode guard plugin (opencode-support D2/D3, oc-13): copy when
    // missing or drifted, same shape as 3e's prompt files — this checkout's
    // OWN `.opencode/plugins/` tree is the source (see Engine::opencode_plugin_dir),
    // never a `packages/bee/` template. A belt that ships only in the source
    // checkout's working tree is inert everywhere else, so this is what makes
    // `bee onboard --apply` install it into a host project at all.
    let opencode_plugin_files = list_opencode_plugin_files(engine);
    if !opencode_plugin_files.is_empty()
        && !exists(&repo_root.join(".opencode").join("plugins"))
    {
        plan.push(plan_item("create_dir", ".opencode/plugins"));
    }
    for name in &opencode_plugin_files {
        let source = read_text_if_exists(&engine.opencode_plugin_dir.join(name));
        let target = repo_root.join(".opencode").join("plugins").join(name);
        if read_text_if_exists(&target) != source {
            plan.push(plan_item("copy_opencode_plugin", &format!(".opencode/plugins/{name}")));
        }
    }

    // 3g. Pi guard extension (pi-support D1): the fourth belt, vendored the
    // same "copy when missing or drifted" way 3f vendors the OpenCode plugin
    // — this checkout's OWN `.pi/extensions/` tree is the source (see
    // Engine::pi_extension_dir). Pi auto-discovers `<cwd>/.pi/extensions/`,
    // so copying the file into the host project IS the whole install: no
    // global directory, no user config, no hook JSON.
    let pi_extension_files = list_pi_extension_files(engine);
    if !pi_extension_files.is_empty() {
        let legacy_file = repo_root.join(".pi").join("extensions").join("bee-guard.ts");
        if exists(&legacy_file) || lstat_if_exists(&legacy_file).is_some() {
            plan.push(plan_item("remove_pi_extension", ".pi/extensions/bee-guard.ts"));
        }
        let guard_dir = repo_root.join(".pi").join("extensions").join("bee-guard");
        if !exists(&guard_dir) {
            plan.push(plan_item("create_dir", ".pi/extensions/bee-guard"));
        }
        for rel in &pi_extension_files {
            let source = read_text_if_exists(&engine.pi_extension_dir.join(rel));
            let target = repo_root.join(".pi").join("extensions").join(rel);
            if read_text_if_exists(&target) != source {
                plan.push(plan_item("copy_pi_extension", &format!(".pi/extensions/{rel}")));
            }
        }
        if exists(&guard_dir) {
            let mut stale: Vec<String> = read_dir_sorted(&guard_dir)
                .into_iter()
                .filter(|e| e.is_file && !e.is_symlink && e.name.ends_with(".ts") && !pi_extension_files.contains(&format!("bee-guard/{}", e.name)))
                .map(|e| e.name)
                .collect();
            stale.sort();
            for name in stale {
                plan.push(plan_item("remove_pi_extension", &format!(".pi/extensions/bee-guard/{name}")));
            }
        }
    }

    let agy_hooks_path = repo_root.join(".agents").join("hooks.json");
    if super::agy_belt::needs_apply(&agy_hooks_path) {
        plan.push(plan_item("agy_belt", ".agents/hooks.json"));
    }

    let current_exe = opts.current_exe.clone().or_else(|| std::env::current_exe().ok());
    if let Some(current_exe) = current_exe {
        let binary_rel = if cfg!(windows) {
            if repo_root.join(".bee").join("bin").join("bee.exe").symlink_metadata().is_ok() {
                ".bee/bin/bee.exe"
            } else if repo_root.join(".bee").join("bin").join("bee").symlink_metadata().is_ok() {
                ".bee/bin/bee"
            } else {
                ".bee/bin/bee.exe"
            }
        } else if repo_root.join(".bee").join("bin").join("bee").symlink_metadata().is_ok() {
            ".bee/bin/bee"
        } else if repo_root.join(".bee").join("bin").join("bee.exe").symlink_metadata().is_ok() {
            ".bee/bin/bee.exe"
        } else {
            ".bee/bin/bee"
        };
        let target_path = repo_root.join(binary_rel);
        let is_symlink = target_path
            .symlink_metadata()
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        let canon_exe = current_exe.canonicalize().ok();
        let canon_target = target_path.canonicalize().ok();
        let same_file = canon_exe.is_some() && canon_exe == canon_target;
        let symlink_to_other_checkout = is_symlink
            && (canon_target
                .as_ref()
                .map(|c| !c.starts_with(repo_root))
                .unwrap_or(false)
                || target_path
                    .read_link()
                    .map(|d| d.is_absolute() && !d.starts_with(repo_root))
                    .unwrap_or(false));

        if !same_file && !symlink_to_other_checkout {
            if target_path.exists() {
                if !files_have_same_bytes(&target_path, &current_exe) {
                    plan.push(plan_item("copy_binary", binary_rel));
                }
            } else if hooks_expect_binary(repo_root, opts, codex_hybrid) {
                plan.push(plan_item("copy_binary", binary_rel));
            }
        }
    }

    // 4. learnings stub
    if !exists(&join_rel(repo_root, "docs/history/learnings/critical-patterns.md")) {
        plan.push(plan_item("create_stub", "docs/history/learnings/critical-patterns.md"));
    }
    // 4a. state-layer skeletons
    for name in ["reading-map.md", "system-overview.md"] {
        if !exists(&join_rel(repo_root, &format!("docs/specs/{name}"))) {
            plan.push(plan_item("create_specs_stub", &format!("docs/specs/{name}")));
        }
    }

    // 4b. .gitignore managed block (D1)
    let gitignore_text = read_text_if_exists(&repo_root.join(".gitignore"));
    if gitignore_text.trim().is_empty() {
        plan.push(plan_item("create_gitignore_block", ".gitignore"));
    } else if !gitignore_block_present(&gitignore_text) {
        plan.push(plan_item("append_gitignore_block", ".gitignore"));
    } else if normalize_gitignore_for_compare(
        extract_gitignore_block(&gitignore_text).as_deref().unwrap_or(""),
    ) != rendered_gitignore_block
    {
        plan.push(plan_item("update_gitignore_block", ".gitignore"));
    }

    let gitattributes_text = read_text_if_exists(&repo_root.join(".gitattributes"));
    if gitattributes_text.trim().is_empty() {
        plan.push(plan_item("create_gitattributes_block", ".gitattributes"));
    } else if !gitignore_block_present(&gitattributes_text) {
        plan.push(plan_item("append_gitattributes_block", ".gitattributes"));
    } else if normalize_gitignore_for_compare(
        extract_gitignore_block(&gitattributes_text).as_deref().unwrap_or(""),
    ) != rendered_gitattributes_block
    {
        plan.push(plan_item("update_gitattributes_block", ".gitattributes"));
    }

    // 5-pre. STALE VENDORED HOOKS (R6 cutover — new action).
    //
    // Section 3c has always removed a lib module that left the source
    // (`remove_lib`, derived from the ledger diff, never a pasted list). The
    // hook tree had NO such action: `copy_repo_hook` writes, and nothing ever
    // unlinked. That was survivable while HOOK_FILENAMES only ever grew; it
    // stops being survivable the moment the whole `.mjs` hook set is deleted at
    // once, because every host that ever ran `--repo-hooks` or codex-hybrid
    // would keep eleven dead `.bee/bin/hooks/*.mjs` on disk FOREVER, with no
    // command able to reach them. `.codex/hooks.json` still points at that
    // directory on a host that owns its own catalog, so "dead files nobody
    // deletes" is not cosmetic — it is a hook tree that can still be launched.
    //
    // Derivation matches `remove_lib` exactly: the previous ledger's key set
    // minus the current source's, intersected with what is actually on disk. It
    // therefore fires for hosts that recorded the old hooks and stays silent
    // for hosts that never vendored any. The `.codex/hooks.json` ledger key is
    // excluded by name — `build_hook_versions` stores it alongside the hook
    // filenames, but it is not a file under `.bee/bin/hooks/` and must never be
    // unlinked by this rule.
    {
        let current_hook_names = list_plugin_hooks(engine);
        let mut previous_hook_names: Vec<String> = Vec::new();
        for ledger_key in ["repo_hooks", "codex_hooks"] {
            let names = onboarding
                .as_ref()
                .and_then(|o| o.get("managed"))
                .and_then(|m| m.get(ledger_key))
                .and_then(Value::as_object)
                .map(|o| o.keys().cloned().collect::<Vec<String>>())
                .unwrap_or_default();
            for name in names {
                if !previous_hook_names.contains(&name) {
                    previous_hook_names.push(name);
                }
            }
        }
        previous_hook_names.sort();
        for name in previous_hook_names {
            if name == ".codex/hooks.json" || name.contains('/') || name.contains('\\') {
                continue; // not a file in the vendored hook directory
            }
            if !current_hook_names.contains(&name)
                && exists(&repo_root.join(".bee").join("bin").join("hooks").join(&name))
            {
                plan.push(plan_item("remove_repo_hook", &format!(".bee/bin/hooks/{name}")));
            }
        }
    }

    // 5. repo hooks fallback (--repo-hooks only)
    if opts.repo_hooks {
        for name in list_plugin_hooks(engine) {
            let source = read_text_if_exists(&engine.plugin_hooks_dir.join(&name));
            let target = repo_root.join(".bee").join("bin").join("hooks").join(&name);
            if read_text_if_exists(&target) != source {
                plan.push(plan_item("copy_repo_hook", &format!(".bee/bin/hooks/{name}")));
            }
        }
        let settings_path = repo_root.join(".claude").join("settings.json");
        if hw::merge_needs_apply(&hw::merge_repo_settings(&settings_path)) {
            plan.push(plan_item("merge_repo_hook_settings", ".claude/settings.json"));
        }
        if !hw::repo_owns_hook_catalog(repo_root) {
            let codex_hooks_path = repo_root.join(".codex").join("hooks.json");
            if hw::merge_needs_apply(&hw::merge_codex_hooks(&codex_hooks_path)) {
                plan.push(plan_item("merge_codex_hooks", ".codex/hooks.json"));
            }
        }
    }

    // 5a. codex-hybrid hooks (GH #22 P0-1)
    if codex_hybrid && !hw::repo_owns_hook_catalog(repo_root) {
        for name in list_plugin_hooks(engine) {
            let source = read_text_if_exists(&engine.plugin_hooks_dir.join(&name));
            let target = repo_root.join(".bee").join("bin").join("hooks").join(&name);
            if read_text_if_exists(&target) != source {
                plan.push(plan_item("copy_repo_hook", &format!(".bee/bin/hooks/{name}")));
            }
        }
        let codex_hooks_path = repo_root.join(".codex").join("hooks.json");
        if hw::merge_needs_apply(&hw::merge_codex_hooks(&codex_hooks_path)) {
            plan.push(plan_item("merge_codex_hooks", ".codex/hooks.json"));
        }
    }

    // 5b-statusline. The host's own status entry (4cac0774), add-only.
    //
    // Ordered AFTER stage 5's `merge_repo_hook_settings` on purpose: both write
    // `.claude/settings.json`, each re-reads it fresh at apply time, and the
    // apply loop backs the file up exactly once — whichever writer reaches it
    // first. Nothing here is gated on `repo_hooks` or `plugin_source`.
    if statusline && statusline_settings_absent {
        plan.push(plan_item("merge_statusline_settings", ".claude/settings.json"));
    }

    if hw::claude_settings_missing(repo_root, opts.claude_settings) {
        plan.push(plan_item("merge_claude_settings", ".claude/settings.json"));
    }

    // 5c. Codex user-config status line (machine-level, add-only)
    if hw::codex_statusline_missing() {
        plan.push(plan_item("ensure_codex_statusline", "~/.codex/config.toml"));
    }

    // 5b. CLAUDE.md @import fallback (D1, default)
    if opts.claude_md {
        let claude_md_path = repo_root.join("CLAUDE.md");
        if !exists(&claude_md_path) {
            plan.push(plan_item("create_claude_md", "CLAUDE.md"));
        } else {
            let existing = read_text_if_exists(&claude_md_path);
            if !claude_md_imports_agents(&existing) {
                plan.push(plan_item("append_claude_md_import", "CLAUDE.md"));
            } else if !claude_md_has_dispatch_section(&existing) {
                plan.push(plan_item("append_claude_md_dispatch", "CLAUDE.md"));
            }
        }
    }

    // 5d. bee agent files (config-rendered, AO10-safe flat sync)
    let claude_in_scope = matches!(opts.runtime.as_str(), "claude" | "both");
    let switching = opts.skillstation && claude_in_scope;
    let agent_start = plan.len();
    plan.extend(compute_agent_file_plan(engine, repo_root, principles_on_hub(repo_root) || switching));
    if switching {
        for item in &mut plan[agent_start..] {
            if item["action"] == "sync_agent_file" {
                item["after_publish"] = json!(true);
            }
        }
    }

    // 5e. OpenCode worker agent files — same source of truth, own frontmatter
    // shape (opencode-support oc-14, D4).
    plan.extend(compute_opencode_agent_file_plan(engine, repo_root));

    // 6. onboarding.json drift (managed versions) — `statusline` is the single
    // post-plan value computed at the top of this function, never a fresh
    // `statusline_opt_in` read (see its comment: that is the one-pass
    // convergence the installer's recheck depends on).
    let desired_managed = build_managed_versions(
        engine,
        &rendered_block,
        &rendered_gitignore_block,
        &rendered_gitattributes_block,
        opts.repo_hooks,
        statusline,
        codex_hybrid,
    );
    let onboarding_current = onboarding.as_ref().is_some_and(|o| {
        o.get("schema_version").and_then(Value::as_str) == Some(T::ONBOARDING_SCHEMA_VERSION)
            && o.get("bee_version").and_then(Value::as_str) == bee_version.as_deref()
            && jsjson::stringify(&subset_managed(
                o.get("managed"),
                opts.repo_hooks,
                statusline,
                codex_hybrid,
            )) == jsjson::stringify(&subset_managed(
                Some(&desired_managed),
                opts.repo_hooks,
                statusline,
                codex_hybrid,
            ))
    });
    if !onboarding_current {
        plan.push(plan_item("write_onboarding", ".bee/onboarding.json"));
    }

    // 7. skill sync (D1-D5, per target)
    let mut alias_skips: Vec<Value> = Vec::new();
    let hub_mode = principles_on_hub(repo_root);
    let hub_mode = hub_mode || switching;
    let mut principles_from_hub = false;
    let mut keep_hub_layout = false;
    let design_only = !opts.sync_skills && (opts.design_packs.is_some() || recorded_packs.is_some());
    if (opts.sync_skills || design_only) && hub_mode && claude_in_scope && !switching {
        let skip = |reason: String| json!({"target": "skillstation-principles", "reason": reason});
        match principles_served_by_hub(engine, &*hub_runner(repo_root), &design_packs) {
            Ok(served) => principles_from_hub = served && opts.sync_skills,
            Err(Unserved::Unreadable(reason)) => {
                keep_hub_layout = hub_layout_installed(repo_root, &design_packs);
                if keep_hub_layout {
                    alias_skips.push(skip(format!("{reason} - the installed hub layout stays")));
                } else if opts.sync_skills {
                    alias_skips.push(skip(reason));
                }
            }
            Err(Unserved::Answered(reason)) => {
                if opts.sync_skills {
                    alias_skips.push(skip(reason));
                }
            }
        }
    }
    let mut skill_sync = if opts.sync_skills {
        compute_skill_sync(
            engine,
            repo_root,
            opts.global_skills,
            &design_packs,
            principles_from_hub,
        )
    } else if design_only {
        compute_design_sync(engine, repo_root, &design_packs, principles_from_hub)
    } else {
        SkillSync {
            source_root: engine.skills_root.join("bee-hive"),
            sources: Default::default(),
            targets: Vec::new(),
            blocked: None,
            legacy_refresh: None,
        }
    };
    if keep_hub_layout {
        for target in skill_sync.targets.iter_mut().filter(|t| t.kind == "repo-claude") {
            let (withheld, items) = std::mem::take(&mut target.items)
                .into_iter()
                .partition(|i| rewrites_hub_layout(i, &design_packs));
            target.items = items;
            target.withheld = withheld
                .iter()
                .filter_map(|i: &Value| i["skill"].as_str().map(str::to_string))
                .collect();
        }
    }
    let mut kept: Vec<Value> = skill_sync.targets.iter().flat_map(|t| t.kept.clone()).collect();
    let mut links = Links::load(Some(engine), repo_root);
    let (related_items, related_skips) = if claude_in_scope {
        let run = hub_runner(repo_root);
        skillstation_items(repo_root, &*run, opts.skillstation, &mut links)
    } else {
        (Vec::new(), Vec::new())
    };
    if skill_sync.blocked.is_none() {
        for target in &skill_sync.targets {
            plan.extend(target.items.iter().cloned());
            if switching && target.kind == "repo-claude" {
                plan.extend(principle_removal_items(engine, &design_packs));
                plan.extend(hub_alias_items(
                    engine, repo_root, &design_packs, true, &mut links, &mut kept,
                ));
            } else if principles_from_hub && target.kind == "repo-claude" {
                plan.extend(hub_alias_items(
                    engine, repo_root, &design_packs, false, &mut links, &mut kept,
                ));
            }
        }
        if let Some(lr) = &skill_sync.legacy_refresh {
            plan.extend(lr.items.iter().cloned());
        }
        let mut recorded = plan.clone();
        recorded.retain(|i| !rewrites_kept_skill(i, &kept));
        recorded.extend(related_items.iter().cloned());
        let stamps = skill_stamp_items(
            repo_root, &skill_sync, &bee_version, &recorded, &links, !opts.sync_skills,
        );
        plan.extend(stamps);
    }

    if opts.skillstation && opts.sync_skills && skill_sync.blocked.is_none() {
        let run = hub_runner(repo_root);
        plan.extend(publish_skillstation_items(engine, &*run, hub_mode, &design_packs));
        if hub_mode {
            plan.extend(publish_principle_items(engine, &*run, &design_packs));
        }
        if switching {
            plan.extend(set_principles_hub_items(repo_root));
            plan.sort_by_key(|i| match (i["after_publish"] == true, i["action"] == "set_principles_hub") {
                (false, _) => 0,
                (true, true) => 1,
                (true, false) => 2,
            });
        }
    }

    plan.retain(|i| !rewrites_kept_skill(i, &kept));
    alias_skips.extend(kept);

    plan.extend(related_items);
    alias_skips.extend(related_skips);

    // 8. host-generated verification skills (verification-ships-to-hosts D3).
    //
    // Appended AFTER section 7 and computed independently of it: these items
    // read the HOST's `.bee/verify/`, never the engine's skill tree, so
    // nothing a host wrote there can withhold, block or reorder bee's own
    // install.
    if opts.sync_skills {
        plan.extend(compute_verify_skill_items(repo_root));
    }

    ComputedPlan {
        plan,
        bee_version,
        rendered_block,
        rendered_gitignore_block,
        rendered_gitattributes_block,
        desired_managed,
        skill_sync,
        alias_skips,
        links,
        codex_hybrid,
        worktree_migration,
    }
}

#[cfg(test)]
mod tests {
    /// LEDGER_GROUPS is what `verbs/cells.rs`'s regen obligation guards. A
    /// managed group that is not in the table is a tree a cell can hand-edit
    /// without ever being told to re-onboard — the silent no-op the R6 cutover
    /// had to avoid. Pin the table against the builder's real key set.
    #[test]
    fn every_managed_group_is_classified() {
        let dir = tempfile::tempdir().unwrap();
        let engine = super::Engine::from_plugin_root(dir.path().to_path_buf());
        // Every optional group ON, so the builder emits its widest key set.
        let managed =
            super::build_managed_versions(&engine, "block", "gitignore", "attrs", true, true, true);
        let built: Vec<&String> = managed.as_object().unwrap().keys().collect();
        let classified: Vec<&str> = super::LEDGER_GROUPS.iter().map(|(k, _)| *k).collect();

        let unclassified: Vec<&&String> =
            built.iter().filter(|k| !classified.contains(&k.as_str())).collect();
        assert!(
            unclassified.is_empty(),
            "build_managed_versions emits managed group(s) {unclassified:?} that LEDGER_GROUPS \
             does not classify. Add them with the host directory they vendor into (or None if \
             they hash a rendered block, not a tree) — otherwise verbs/cells.rs's regen \
             obligation silently stops covering them."
        );
        let stale: Vec<&&str> =
            classified.iter().filter(|k| !built.iter().any(|b| b.as_str() == **k)).collect();
        assert!(
            stale.is_empty(),
            "LEDGER_GROUPS classifies {stale:?}, which build_managed_versions no longer emits — \
             the regen obligation would be guarding a tree nothing writes."
        );
    }

    use super::*;

    #[test]
    fn subset_managed_ignores_prompts_and_optional_maps() {
        let managed = json!({
            "agents_block": "a", "gitignore_block": "g", "gitattributes_block": "ga",
            "helpers": {"x":"1"}, "lib": {}, "expertise": {}, "prompts": {"p":"9"},
            "repo_hooks": {"h":"1"}, "statusline": {"s":"1"}, "codex_hooks": {"c":"1"}
        });
        let bare = subset_managed(Some(&managed), false, false, false);
        let keys: Vec<&str> = bare.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        assert_eq!(
            keys,
            vec!["agents_block", "gitignore_block", "gitattributes_block", "helpers", "lib", "expertise"]
        );
        let full = subset_managed(Some(&managed), true, true, true);
        let keys: Vec<&str> = full.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "agents_block",
                "gitignore_block",
                "gitattributes_block",
                "helpers",
                "lib",
                "expertise",
                "repo_hooks",
                "codex_hooks",
                "statusline"
            ]
        );
        // Missing input falls back the way `||` does.
        let empty = subset_managed(None, false, false, false);
        assert!(empty["agents_block"].is_null());
        assert_eq!(empty["helpers"], json!({}));
    }

    #[test]
    fn core_changes_needed_ignores_legacy_refresh_only_plans() {
        let refresh = json!({"action": "refresh_legacy_global_skill"});
        assert!(!core_changes_needed(&[refresh.clone()]));
        assert!(core_changes_needed(&[refresh, json!({"action": "copy_lib"})]));
        assert!(!core_changes_needed(&[]));
    }

    #[test]
    fn expertise_enumeration_is_recursive_and_posix_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::from_plugin_root(dir.path().to_path_buf());
        std::fs::create_dir_all(engine.expertise_dir.join("tests").join("patterns")).unwrap();
        std::fs::write(engine.expertise_dir.join("tests.md"), "T").unwrap();
        std::fs::write(engine.expertise_dir.join("review.md"), "R").unwrap();
        std::fs::write(engine.expertise_dir.join("notes.txt"), "skip").unwrap();
        std::fs::write(
            engine.expertise_dir.join("tests").join("patterns").join("differential-testing.md"),
            "D",
        )
        .unwrap();
        assert_eq!(
            list_source_expertise(&engine),
            vec![
                "review.md".to_string(),
                "tests.md".to_string(),
                "tests/patterns/differential-testing.md".to_string(),
            ]
        );
    }

    #[test]
    fn vendored_expertise_enumeration_matches_the_source_shape() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join(".bee").join("expertise").join("tests").join("patterns");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("orphan.md"), "O").unwrap();
        std::fs::write(dir.path().join(".bee").join("expertise").join("tests.md"), "T").unwrap();
        assert_eq!(
            list_vendored_expertise(&dir.path().join(".bee").join("expertise")),
            vec!["tests.md".to_string(), "tests/patterns/orphan.md".to_string()]
        );
    }
}
