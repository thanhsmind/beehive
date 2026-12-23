// onboard::skills — the per-target skill-sync stage (D1–D5, D9).
//
// Provenance: onboard_bee.mjs entryIdentity (l. 1008), detectAliasCollisions
// (l. 1016), detectNestedAlias (l. 1047), aliasBlockedItem (l. 1076),
// computeSkillItems (l. 1088), computeSkillSyncTarget (l. 1210),
// aggregateSkillBlocked (l. 1382), hostLibDowngradeBlock (l. 1412),
// computeLegacyGlobalRefresh (l. 1463), computeSkillSync (l. 1547),
// applySyncSkill (l. 1672), applyRemoveSkill (l. 1758) and
// blockedSourceIdentitySkillSync (l. 2980).

use super::render::{
    list_bee_skill_entries, manifest_fingerprint, render_skill_bytes, runtime_for_target_kind,
    validate_skill_tree_markers, walk_skill_tree, Walk,
};
use super::apply::Writes;
use super::source::{
    read_host_version_strict, read_manifest_version_strict, read_version_strict,
    repo_target_segments_joined,
    skill_sync_targets, skills_target_root, unknown_versions_triple, compare_versions, Engine,
    ReleaseIdentity, VersionState,
};
use super::templates::{REPO_SKILL_TARGETS, SKILLS_VERSION_STAMP};
use super::util::{
    entry_identity, exists, is_under, join_rel, lstat_if_exists, path_resolve, read_text_if_exists,
    realpath,
    write_file_atomic_random, Dirent, EntryId,
};
use crate::verbs::skillstation_group::carries_alias_marker;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

// ── plan items ─────────────────────────────────────────────────────────────

fn item(action: &str, skill: &str, path: &str, scope: &str) -> Value {
    let mut m = Map::new();
    m.insert("action".into(), json!(action));
    m.insert("skill".into(), json!(skill));
    m.insert("path".into(), json!(path));
    m.insert("scope".into(), json!(scope));
    Value::Object(m)
}

fn blocked_item(action: &str, skill: &str, path: &str, scope: &str, reason: String) -> Value {
    let mut v = item(action, skill, path, scope);
    v.as_object_mut().unwrap().insert("reason".into(), json!(reason));
    v
}

/// aliasBlockedItem (l. 1076): alias identity is always probed under
/// targetRoot, so `scope` is "installed".
fn alias_blocked_item(name: &str, detail: &str) -> Value {
    blocked_item(
        "blocked_alias",
        name,
        name,
        "installed",
        format!("installed {name} {detail} - blocked, never sync-then-delete"),
    )
}

fn sync_item(name: &str, source: &Path) -> Value {
    let mut v = item("sync_skill", name, name, "installed");
    v.as_object_mut().unwrap().insert("source".into(), json!(source.to_string_lossy()));
    v
}

fn with_target(mut v: Value, target: &str) -> Value {
    v.as_object_mut().unwrap().insert("target".into(), json!(target));
    v
}

#[derive(Debug, Clone, Default)]
pub struct SkillSources {
    pub skills_root: PathBuf,
    pub design_root: PathBuf,
    pub design_packs: Vec<String>,
    pub without_principles: bool,
}

pub const PRINCIPLE_PREFIX: &str = "bee-principle-";

pub const HUB_SERVED_SKILLS: [&str; 14] = [
    "bee-how",
    "bee-teach",
    "bee-technical-writing",
    "bee-why",
    "bee-writing-skills",
    "bee-unslop",
    "bee-researching",
    "bee-knowledge-setup",
    "bee-knowledge-upkeep",
    "bee-verifying",
    "bee-verify-upkeep",
    "bee-wayfinding",
    "bee-grooming",
    "bee-deploying",
];

pub fn is_hub_served(name: &str) -> bool {
    name.starts_with(PRINCIPLE_PREFIX) || HUB_SERVED_SKILLS.contains(&name)
}

pub fn frontmatter_description(skill_md: &str) -> Option<String> {
    let (front, _) = crate::textutil::split_frontmatter(skill_md);
    let mut lines = front.lines();
    let head = lines.find_map(|line| line.strip_prefix("description:"))?.trim();
    let text = if matches!(head, ">" | ">-" | ">+" | "|" | "|-" | "|+") {
        lines
            .take_while(|l| l.starts_with(' ') || l.starts_with('\t') || l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        head.trim_matches(|c| c == '"' || c == '\'').to_string()
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

pub fn frontmatter_disables_model(skill_md: &str) -> bool {
    let (front, _) = crate::textutil::split_frontmatter(skill_md);
    front
        .lines()
        .find_map(|line| line.strip_prefix("disable-model-invocation:"))
        .is_some_and(|v| v.trim().trim_matches(|c| c == '"' || c == '\'') == "true")
}

pub fn design_picked(design_packs: &[String], name: &str) -> bool {
    !design_packs.is_empty()
        && (name == "bee-design"
            || name
                .strip_prefix("bee-design-")
                .is_some_and(|pack| design_packs.iter().any(|p| p == pack)))
}

impl SkillSources {
    fn picks(&self, name: &str) -> bool {
        design_picked(&self.design_packs, name)
    }

    fn entries(&self) -> Vec<(&Path, Dirent)> {
        let skills = list_bee_skill_entries(&self.skills_root)
            .into_iter()
            .filter(|e| !(self.without_principles && is_hub_served(&e.name)))
            .map(|e| (self.skills_root.as_path(), e));
        let design = list_bee_skill_entries(&self.design_root)
            .into_iter()
            .filter(|e| self.picks(&e.name) && !self.without_principles)
            .map(|e| (self.design_root.as_path(), e));
        skills.chain(design).collect()
    }
}

// ── alias detection (win32 defect fix rides entry_identity, see util.rs) ───

/// detectAliasCollisions (l. 1016): probe every candidate name under the
/// target root; two DIFFERENT names on one physical identity collide.
fn detect_alias_collisions(source_names: &[String], target_root: &Path) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for n in source_names {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    for entry in list_bee_skill_entries(target_root) {
        if !names.contains(&entry.name) {
            names.push(entry.name);
        }
    }
    let mut by_identity: Vec<(EntryId, Vec<String>)> = Vec::new();
    for name in names {
        let Some(id) = entry_identity(&target_root.join(&name)) else { continue };
        match by_identity.iter_mut().find(|(k, _)| *k == id) {
            Some((_, v)) => v.push(name),
            None => by_identity.push((id, vec![name])),
        }
    }
    let mut collided: Vec<String> = Vec::new();
    for (_, alias_names) in by_identity {
        if alias_names.len() > 1 {
            for n in alias_names {
                if !collided.contains(&n) {
                    collided.push(n);
                }
            }
        }
    }
    collided
}

/// detectNestedAlias (l. 1047): the same check inside ONE skill.
fn detect_nested_alias(
    target_dir: &Path,
    source_walk: &Walk,
    target_walk: &Walk,
) -> Option<(String, String)> {
    let mut rels: Vec<String> = Vec::new();
    let push = |r: &String, rels: &mut Vec<String>| {
        if !rels.contains(r) {
            rels.push(r.clone());
        }
    };
    for (r, _) in &source_walk.files {
        push(r, &mut rels);
    }
    for r in &source_walk.dirs {
        push(r, &mut rels);
    }
    for (r, _) in &target_walk.files {
        push(r, &mut rels);
    }
    for r in &target_walk.dirs {
        push(r, &mut rels);
    }
    let mut by_identity: Vec<(EntryId, String)> = Vec::new();
    for rel in rels {
        let Some(id) = entry_identity(&join_rel(target_dir, &rel)) else { continue };
        if let Some((_, existing)) = by_identity.iter().find(|(k, _)| *k == id) {
            if existing != &rel {
                return Some((existing.clone(), rel));
            }
        } else {
            by_identity.push((id, rel));
        }
    }
    None
}

// ── computeSkillItems ──────────────────────────────────────────────────────

/// computeSkillItems (l. 1088): D4/D5 drift plan items. Content difference IS
/// drift, at any version (D5); a bee-* skill absent from the anchored source
/// IS an intentional removal (D2).
pub fn compute_skill_items(sources: &SkillSources, target_root: &Path, runtime: &str) -> Vec<Value> {
    let mut items = Vec::new();
    let render = |buf: &[u8]| render_skill_bytes(buf, runtime);
    let source_entries = sources.entries();
    let source_names: Vec<String> = source_entries.iter().map(|(_, e)| e.name.clone()).collect();
    let alias_collisions = detect_alias_collisions(&source_names, target_root);

    for (source_root, entry) in &source_entries {
        let name = &entry.name;
        if alias_collisions.contains(name) {
            items.push(alias_blocked_item(
                name,
                "shares one physical entry with a differently-named bee-* entry (case-insensitive alias)",
            ));
            continue;
        }
        if entry.is_symlink {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                name,
                "source",
                format!("source {name} is a symlink - skipped, never followed"),
            ));
            continue;
        }
        if !entry.is_dir {
            continue; // stray bee-* file in source: not a skill dir
        }
        let source_walk = walk_skill_tree(&source_root.join(name), Some(&render));
        if let Some(b) = &source_walk.blocked {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                &format!("{name}/{}", b.path),
                "source",
                format!("source {name} contains a {} at {} - skipped", b.reason, b.path),
            ));
            continue;
        }
        let target_dir = target_root.join(name);
        let target_stat = lstat_if_exists(&target_dir);
        if target_stat.is_some_and(|s| s.is_symlink) {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                name,
                "installed",
                format!("installed {name} is a symlink (plausibly a live checkout) - skipped, never written through or unlinked"),
            ));
            continue;
        }
        if !target_stat.is_some_and(|s| s.is_dir) {
            items.push(sync_item(name, source_root));
            continue;
        }
        let target_walk = walk_skill_tree(&target_dir, None);
        if let Some(b) = &target_walk.blocked {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                &format!("{name}/{}", b.path),
                "installed",
                format!("installed {name} contains a {} at {} - skipped, nothing inside it written or deleted", b.reason, b.path),
            ));
            continue;
        }
        if let Some((a, b)) = detect_nested_alias(&target_dir, &source_walk, &target_walk) {
            items.push(alias_blocked_item(
                name,
                &format!("has nested entries {a} and {b} resolving to one physical entry (case-insensitive alias)"),
            ));
            continue;
        }
        if manifest_fingerprint(&source_walk.files) != manifest_fingerprint(&target_walk.files) {
            items.push(sync_item(name, source_root));
        }
    }

    for entry in list_bee_skill_entries(target_root) {
        let name = &entry.name;
        if source_names.contains(name) {
            continue;
        }
        if sources.without_principles
            && entry.is_dir
            && !entry.is_symlink
            && (HUB_SERVED_SKILLS.contains(&name.as_str()) || sources.picks(name))
            && carries_alias_marker(
                &read_text_if_exists(&target_root.join(name).join("SKILL.md")),
                name,
            )
        {
            continue;
        }
        if alias_collisions.contains(name) {
            items.push(alias_blocked_item(
                name,
                "shares one physical entry with a differently-named bee-* entry (case-insensitive alias)",
            ));
            continue;
        }
        if entry.is_symlink {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                name,
                "installed",
                format!("installed {name} is a symlink (plausibly a live checkout) - skipped, never unlinked"),
            ));
            continue;
        }
        if !entry.is_dir {
            continue; // deletion domain is /^bee-/ DIRECTORY entries only (D4)
        }
        let target_walk = walk_skill_tree(&target_root.join(name), None);
        if let Some(b) = &target_walk.blocked {
            items.push(blocked_item(
                "blocked_symlink",
                name,
                &format!("{name}/{}", b.path),
                "installed",
                format!("installed {name} contains a {} at {} - skipped, nothing deleted", b.reason, b.path),
            ));
            continue;
        }
        items.push(item("remove_skill", name, name, "installed"));
    }

    items
}

// ── per-target resolution ──────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct TargetBlocked {
    pub status: String,
    pub reason: String,
    pub forceable: bool,
}

impl TargetBlocked {
    fn to_json(&self) -> Value {
        json!({"status": self.status, "reason": self.reason, "forceable": self.forceable})
    }
}

#[derive(Debug, Clone)]
pub struct SkillTarget {
    pub kind: String,
    pub target_root: PathBuf,
    pub mode: Option<&'static str>,
    pub versions: Option<Value>,
    pub blocked: Option<TargetBlocked>,
    pub items: Vec<Value>,
    pub unmarked: Option<String>,
    pub kept: Vec<Value>,
    pub withheld: Vec<String>,
}

impl SkillTarget {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("kind".into(), json!(self.kind));
        m.insert("target_root".into(), json!(self.target_root.to_string_lossy()));
        m.insert("mode".into(), self.mode.map(|s| json!(s)).unwrap_or(Value::Null));
        m.insert("versions".into(), self.versions.clone().unwrap_or(Value::Null));
        m.insert(
            "blocked".into(),
            self.blocked.as_ref().map(TargetBlocked::to_json).unwrap_or(Value::Null),
        );
        m.insert("items".into(), Value::Array(self.items.clone()));
        Value::Object(m)
    }
    /// The reduced shape main() emits for a blocked recheck (l. 4297).
    pub fn to_recheck_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("kind".into(), json!(self.kind));
        m.insert("target_root".into(), json!(self.target_root.to_string_lossy()));
        m.insert(
            "blocked".into(),
            self.blocked.as_ref().map(TargetBlocked::to_json).unwrap_or(Value::Null),
        );
        m.insert("versions".into(), self.versions.clone().unwrap_or(Value::Null));
        Value::Object(m)
    }
}

#[derive(Debug, Clone)]
pub struct AggBlocked {
    pub status: String,
    pub reason: String,
    pub forceable: bool,
    pub versions: Value,
}

#[derive(Debug, Clone, Default)]
pub struct LegacyRefresh {
    pub target_root: PathBuf,
    pub items: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct SkillSync {
    pub source_root: PathBuf,
    pub sources: SkillSources,
    pub targets: Vec<SkillTarget>,
    pub blocked: Option<AggBlocked>,
    pub legacy_refresh: Option<LegacyRefresh>,
}

struct TargetInput<'a> {
    real_repo: &'a Path,
    sources: &'a SkillSources,
    real_source: &'a Path,
    source_version: &'a VersionState,
    host_version: &'a VersionState,
    kind: &'a str,
    target_root: &'a Path,
}

/// computeSkillSyncTarget (l. 1210): one target's resolution + the D3
/// three-version preflight. Fully read-only.
fn compute_skill_sync_target(input: TargetInput<'_>) -> SkillTarget {
    let mut target = SkillTarget {
        kind: input.kind.to_string(),
        target_root: input.target_root.to_path_buf(),
        mode: None,
        versions: None,
        blocked: None,
        items: Vec::new(),
        unmarked: None,
        kept: Vec::new(),
        withheld: Vec::new(),
    };
    let refuse = |mut t: SkillTarget, reason: String| -> SkillTarget {
        t.versions = Some(unknown_versions_triple());
        t.blocked = Some(TargetBlocked {
            status: "blocked_no_source".into(),
            reason,
            forceable: false,
        });
        t
    };

    // Never realpath a nonexistent target (absent target = fresh install);
    // ancestor overlap fails closed (F6).
    let target_exists = exists(input.target_root);
    let real_target = if target_exists {
        realpath(input.target_root).unwrap_or_else(|| input.target_root.to_path_buf())
    } else {
        path_resolve(&input.target_root.to_string_lossy())
    };

    if input.kind == "global" {
        if real_target == input.real_repo
            || is_under(input.real_repo, &real_target)
            || is_under(&real_target, input.real_repo)
        {
            return refuse(target, "repo root and the global skills root overlap (one contains the other) - a repo inside the managed skill target must never be touched by its own onboard, refusing fail-closed".into());
        }
    } else if target_exists && !is_under(&real_target, input.real_repo) {
        return refuse(
            target,
            format!(
                "managed in-repo skills root {} resolves outside the repo root - refusing fail-closed",
                repo_target_segments_joined(input.kind)
            ),
        );
    }

    if target_exists && input.real_source == real_target {
        target.mode = Some("noop"); // running the installed copy itself (D2)
    } else if is_under(&real_target, input.real_source) || is_under(input.real_source, &real_target)
    {
        return refuse(
            target,
            "source and target skill roots overlap (one contains the other) - refusing fail-closed"
                .into(),
        );
    } else {
        target.mode = Some(if target_exists { "sync" } else { "fresh" });
    }

    // Three-version preflight (D3), per target.
    let installed_hive = input.target_root.join("bee-hive");
    let mut installed_tree_exists = false;
    if target_exists {
        match super::util::read_dir_sorted_checked(input.target_root) {
            Ok(entries) => {
                installed_tree_exists = entries.iter().any(|e| e.name.starts_with("bee-"));
            }
            Err(()) => installed_tree_exists = true, // unreadable target: fail closed
        }
    }
    let stamp_path = input.target_root.join(SKILLS_VERSION_STAMP);
    let stamp_present = lstat_if_exists(&stamp_path).is_some();
    let installed_version = if target.mode == Some("noop") {
        input.source_version.clone()
    } else if stamp_present {
        read_manifest_version_strict(&stamp_path)
    } else {
        let retired = read_version_strict(
            &installed_hive.join("templates").join("lib").join("state.mjs"),
            installed_tree_exists,
            Some(input.target_root),
        );
        match input.host_version.value() {
            Some(host) if retired.is_unknown() && installed_tree_exists => {
                target.unmarked = Some(host.to_string());
                input.host_version.clone()
            }
            _ => retired,
        }
    };
    target.versions = Some(json!({
        "source": input.source_version.label(),
        "host_helpers": input.host_version.label(),
        "installed_skills": installed_version.label(),
    }));

    let unknowns: Vec<&str> = [
        ("source", input.source_version),
        ("host_helpers", input.host_version),
        ("installed_skills", &installed_version),
    ]
    .into_iter()
    .filter(|(_, v)| v.is_unknown())
    .map(|(n, _)| n)
    .collect();
    if !unknowns.is_empty() {
        target.blocked = Some(TargetBlocked {
            status: "blocked_downgrade".into(),
            reason: format!(
                "version unresolvable for {}: tree exists but its version cannot be read - refusing (never forceable)",
                unknowns.join(", ")
            ),
            forceable: false,
        });
        return target;
    }
    let mut older: Vec<String> = Vec::new();
    if let (Some(sv), Some(hv)) = (input.source_version.value(), input.host_version.value())
        && compare_versions(sv, hv).is_lt() {
            older.push(format!("host_helpers {hv}"));
        }
    if let (Some(sv), Some(iv)) = (input.source_version.value(), installed_version.value())
        && compare_versions(sv, iv).is_lt() {
            older.push(format!("installed_skills {iv}"));
        }
    if !older.is_empty() {
        let all_numeric = input.source_version.is_resolved()
            && input.host_version.is_resolved()
            && installed_version.is_resolved();
        let tail = if all_numeric {
            " - refusing (--force-downgrade overrides after review)"
        } else {
            " - refusing (not forceable: not all versions resolved numeric)"
        };
        target.blocked = Some(TargetBlocked {
            status: "blocked_downgrade".into(),
            reason: format!(
                "source {} is older than {}{tail}",
                input.source_version.value().unwrap_or("unknown"),
                older.join(" and ")
            ),
            forceable: all_numeric,
        });
    }

    if matches!(target.mode, Some("sync") | Some("fresh"))
        && target.blocked.as_ref().is_none_or(|b| b.forceable)
    {
        target.items =
            compute_skill_items(input.sources, input.target_root, runtime_for_target_kind(input.kind))
                .into_iter()
                .map(|i| with_target(i, input.kind))
                .collect();
    }
    target
}

/// aggregateSkillBlocked (l. 1382): blocked-first across targets.
fn aggregate_skill_blocked(targets: &[SkillTarget]) -> Option<AggBlocked> {
    let blocked: Vec<&SkillTarget> = targets.iter().filter(|t| t.blocked.is_some()).collect();
    if blocked.is_empty() {
        return None;
    }
    let multi = blocked.len() > 1 || targets.len() > 1;
    let reasons: Vec<String> = blocked
        .iter()
        .map(|t| {
            let b = t.blocked.as_ref().unwrap();
            if multi {
                format!("[{}] {}", t.kind, b.reason)
            } else {
                b.reason.clone()
            }
        })
        .collect();
    let first = blocked[0];
    Some(AggBlocked {
        status: first.blocked.as_ref().unwrap().status.clone(),
        reason: reasons.join("; "),
        forceable: blocked.iter().all(|t| t.blocked.as_ref().unwrap().forceable),
        versions: first.versions.clone().unwrap_or(Value::Null),
    })
}

/// hostLibDowngradeBlock (l. 1412): target-independent runtime-lib guard
/// (VER-02..06).
/// VER-04's downgrade guard. R6 CUTOVER: `host_version` is now read from
/// `.bee/onboarding.json`'s `bee_version` rather than the deleted
/// `.bee/bin/lib/state.mjs`, so the messages name the marker that actually
/// exists. The GUARD is unchanged: an installed host that is NEWER than the
/// source refuses (forceably), and an installed host whose version cannot be
/// resolved refuses outright.
fn host_lib_downgrade_block(
    source_version: &VersionState,
    host_version: &VersionState,
) -> Option<AggBlocked> {
    if matches!(host_version, VersionState::Absent) {
        return None; // VER-04: fresh install
    }
    let versions = json!({
        "source": source_version.label(),
        "host_helpers": host_version.label(),
        "installed_skills": host_version.label(),
    });
    if !source_version.is_resolved() || !host_version.is_resolved() {
        return Some(AggBlocked {
            status: "blocked_downgrade".into(),
            reason: format!(
                "installed bee version in .bee/onboarding.json unresolvable (source {}, installed {}) - refusing (never forceable)",
                source_version.label(),
                host_version.label()
            ),
            forceable: false,
            versions,
        });
    }
    if compare_versions(source_version.value().unwrap(), host_version.value().unwrap()).is_lt() {
        return Some(AggBlocked {
            status: "blocked_downgrade".into(),
            reason: format!(
                "source {} is older than the installed bee {} recorded in .bee/onboarding.json - refusing (--force-downgrade overrides after review)",
                source_version.value().unwrap(),
                host_version.value().unwrap()
            ),
            forceable: true,
            versions,
        });
    }
    None
}

/// computeLegacyGlobalRefresh (l. 1463): strictly additive best-effort pass
/// over ~/.claude/skills. Never creates, never deletes, never blocks.
fn compute_legacy_global_refresh(
    sources: &SkillSources,
    real_source: &Path,
    real_repo: &Path,
    source_version: &VersionState,
) -> LegacyRefresh {
    let global_root = skills_target_root();
    let mut out = LegacyRefresh { target_root: global_root.clone(), items: Vec::new() };
    if !exists(&global_root) {
        return out; // nothing installed there -> never create
    }
    let Some(real_global) = realpath(&global_root) else { return out };
    if real_source == real_global {
        return out; // never self-copy
    }
    if real_repo == real_global
        || is_under(real_repo, &real_global)
        || is_under(&real_global, real_repo)
        || is_under(&real_global, real_source)
        || is_under(real_source, &real_global)
    {
        return out;
    }
    let global_stamp = global_root.join(SKILLS_VERSION_STAMP);
    let installed_version = if lstat_if_exists(&global_stamp).is_some() {
        read_manifest_version_strict(&global_stamp)
    } else {
        read_version_strict(
            &global_root.join("bee-hive").join("templates").join("lib").join("state.mjs"),
            true,
            Some(&global_root),
        )
    };
    if let (Some(sv), Some(iv)) = (source_version.value(), installed_version.value())
        && compare_versions(sv, iv).is_lt() {
            return out; // never downgrade the legacy global
        }
    for it in compute_skill_items(sources, &global_root, "claude") {
        let action = it["action"].as_str().unwrap_or("").to_string();
        if action == "remove_skill" {
            continue; // never delete from the legacy global root
        }
        let skill = it["skill"].as_str().unwrap_or("").to_string();
        let Some(st) = lstat_if_exists(&global_root.join(&skill)) else { continue };
        if action == "sync_skill" {
            if st.is_symlink || !st.is_dir {
                continue;
            }
            let mut refreshed = it.clone();
            let obj = refreshed.as_object_mut().unwrap();
            obj.insert("action".into(), json!("refresh_legacy_global_skill"));
            obj.insert("scope".into(), json!("installed"));
            obj.insert("target".into(), json!("legacy-global"));
            out.items.push(refreshed);
            continue;
        }
        out.items.push(with_target(it, "legacy-global"));
    }
    out
}

pub(super) fn managed_kind<'a>(repo_root: &Path, kind: &'a str) -> &'a str {
    let real = |wanted: &str| {
        let (_, segments) = REPO_SKILL_TARGETS.iter().find(|(k, _)| *k == wanted)?;
        realpath(&segments.iter().fold(repo_root.to_path_buf(), |dir, part| dir.join(part)))
    };
    let Some(folder) = real(kind) else { return kind };
    if !realpath(repo_root).is_some_and(|repo| is_under(&folder, &repo)) {
        return kind;
    }
    REPO_SKILL_TARGETS
        .iter()
        .rev()
        .find(|(k, _)| real(k).as_ref() == Some(&folder))
        .map_or(kind, |(k, _)| *k)
}

/// computeSkillSync (l. 1547): D2 resolution over ALL sync targets.
pub fn compute_skill_sync(
    engine: &Engine,
    repo_root: &Path,
    global_skills: bool,
    design_packs: &[String],
    principles_on_hub: bool,
) -> SkillSync {
    let source_root = engine.skills_root.clone();
    let sources = SkillSources {
        skills_root: source_root.clone(),
        design_root: engine.design_root.clone(),
        design_packs: design_packs.to_vec(),
        without_principles: false,
    };
    let claude_sources = SkillSources { without_principles: principles_on_hub, ..sources.clone() };
    let target_specs = skill_sync_targets(repo_root, global_skills);

    let block_all = |reason: String, status: &str| -> SkillSync {
        let blocked = TargetBlocked {
            status: status.to_string(),
            reason: reason.clone(),
            forceable: false,
        };
        SkillSync {
            source_root: source_root.clone(),
            sources: SkillSources::default(),
            targets: target_specs
                .iter()
                .map(|(kind, root)| SkillTarget {
                    kind: kind.clone(),
                    target_root: root.clone(),
                    mode: None,
                    versions: Some(unknown_versions_triple()),
                    blocked: Some(blocked.clone()),
                    items: Vec::new(),
                    unmarked: None,
                    kept: Vec::new(),
                    withheld: Vec::new(),
                })
                .collect(),
            blocked: Some(AggBlocked {
                status: status.to_string(),
                reason,
                forceable: false,
                versions: unknown_versions_triple(),
            }),
            legacy_refresh: None,
        }
    };

    // Identity anchor (F2): the engine and skills tree must share one
    // legitimate package root.
    let identity_ok = (|| {
        let bee_hive = realpath(&source_root.join("bee-hive"))?;
        let real_plugin_root = realpath(&engine.plugin_root)?;
        let contained = bee_hive != real_plugin_root && is_under(&bee_hive, &real_plugin_root);
        // R6 CUTOVER: the anchor payload used to be `packages/bee/lib/state.mjs`.
        // It is now the AGENTS block template — the same tree (`templates_dir`),
        // the same "this root really is a bee engine" question, and the file
        // `Engine::locate` already keys on, so the two can never disagree about
        // what counts as a package root.
        let payload_readable = exists(&engine.agents_block_template);
        Some(contained && payload_readable)
    })()
    .unwrap_or(false);
    if !identity_ok {
        return block_all(
            "no authoritative skill source: the engine and skills tree do not share one legitimate package root".into(),
            "blocked_no_source",
        );
    }

    // Whole-tree marker-grammar gate (D9).
    let marker_errors = validate_skill_tree_markers(&source_root);
    if !marker_errors.is_empty() {
        return block_all(
            format!(
                "skill source markers are malformed - refusing to render, zero writes: {}",
                marker_errors.join("; ")
            ),
            "blocked_render",
        );
    }

    let real_source = realpath(&source_root).unwrap_or_else(|| source_root.clone());
    let real_repo =
        realpath(repo_root).unwrap_or_else(|| path_resolve(&repo_root.to_string_lossy()));

    // R6 CUTOVER: source version from `.claude-plugin/plugin.json`, host
    // version from `.bee/onboarding.json` — see onboard::source for why the
    // two `.mjs` markers these replace could not simply be dropped.
    let source_version = read_manifest_version_strict(
        &engine.plugin_root.join(".claude-plugin").join("plugin.json"),
    );
    let host_version = read_host_version_strict(repo_root);

    let mut targets = Vec::new();
    for (kind, target_root) in &target_specs {
        targets.push(compute_skill_sync_target(TargetInput {
            real_repo: &real_repo,
            sources: if kind.as_str() == "repo-claude" { &claude_sources } else { &sources },
            real_source: &real_source,
            source_version: &source_version,
            host_version: &host_version,
            kind,
            target_root,
        }));
    }
    targets.retain(|t| managed_kind(repo_root, &t.kind) == t.kind);
    super::unmarked::protect(engine, repo_root, &mut targets);
    let mut blocked = aggregate_skill_blocked(&targets);
    if blocked.is_none() {
        blocked = host_lib_downgrade_block(&source_version, &host_version);
    }
    let legacy_refresh = if global_skills {
        None
    } else {
        Some(compute_legacy_global_refresh(
            &sources,
            &real_source,
            &real_repo,
            &source_version,
        ))
    };
    SkillSync { source_root, sources, targets, blocked, legacy_refresh }
}

pub fn compute_design_sync(
    engine: &Engine,
    repo_root: &Path,
    design_packs: &[String],
    principles_on_hub: bool,
) -> SkillSync {
    let sources = SkillSources {
        design_root: engine.design_root.clone(),
        design_packs: design_packs.to_vec(),
        ..SkillSources::default()
    };
    let claude_sources = SkillSources { without_principles: principles_on_hub, ..sources.clone() };
    let real_repo =
        realpath(repo_root).unwrap_or_else(|| path_resolve(&repo_root.to_string_lossy()));
    let mut targets: Vec<SkillTarget> = skill_sync_targets(repo_root, false)
        .into_iter()
        .filter(|(kind, _)| managed_kind(repo_root, kind) == kind)
        .map(|(kind, target_root)| {
            let target_exists = exists(&target_root);
            let mut target = SkillTarget {
                mode: Some(if target_exists { "sync" } else { "fresh" }),
                versions: None,
                blocked: None,
                items: Vec::new(),
                unmarked: None,
                kept: Vec::new(),
                withheld: Vec::new(),
                kind,
                target_root,
            };
            if target_exists
                && !realpath(&target.target_root).is_some_and(|r| is_under(&r, &real_repo))
            {
                target.blocked = Some(TargetBlocked {
                    status: "blocked_no_source".into(),
                    reason: format!(
                        "managed in-repo skills root {} resolves outside the repo root - refusing fail-closed",
                        repo_target_segments_joined(&target.kind)
                    ),
                    forceable: false,
                });
                return target;
            }
            target.items = compute_skill_items(
                if target.kind == "repo-claude" { &claude_sources } else { &sources },
                &target.target_root,
                runtime_for_target_kind(&target.kind),
            )
            .into_iter()
            .filter(|i| {
                i["skill"].as_str().is_some_and(|s| s == "bee-design" || s.starts_with("bee-design-"))
            })
            .map(|i| with_target(i, &target.kind))
            .collect();
            target
        })
        .collect();
    super::unmarked::protect(engine, repo_root, &mut targets);
    SkillSync {
        source_root: engine.design_root.clone(),
        sources,
        targets,
        blocked: None,
        legacy_refresh: None,
    }
}

/// blockedSourceIdentitySkillSync (l. 2980).
pub fn blocked_source_identity_skill_sync(
    engine: &Engine,
    repo_root: &Path,
    sync_skills: bool,
    global_skills: bool,
    identity: &ReleaseIdentity,
) -> SkillSync {
    let target_specs =
        if sync_skills { skill_sync_targets(repo_root, global_skills) } else { Vec::new() };
    let versions = json!({
        "source": identity.components[0].1.label(),
        "host_helpers": "unknown",
        "installed_skills": "unknown",
    });
    let b = identity.blocked.as_ref().expect("called only for a blocked identity");
    let per_target =
        TargetBlocked { status: b.status.into(), reason: b.reason.clone(), forceable: b.forceable };
    SkillSync {
        source_root: engine.skills_root.clone(),
        sources: SkillSources::default(),
        targets: target_specs
            .into_iter()
            .map(|(kind, target_root)| SkillTarget {
                kind,
                target_root,
                mode: None,
                versions: Some(versions.clone()),
                blocked: Some(per_target.clone()),
                items: Vec::new(),
                unmarked: None,
                kept: Vec::new(),
                withheld: Vec::new(),
            })
            .collect(),
        blocked: Some(AggBlocked {
            status: b.status.into(),
            reason: b.reason.clone(),
            forceable: b.forceable,
            versions,
        }),
        legacy_refresh: None,
    }
}

// ── apply ──────────────────────────────────────────────────────────────────

/// applySyncSkill (l. 1672): mirror one bee-* skill dir into the target,
/// re-verifying the symlink/alias policy at apply time so plan-to-apply races
/// fail closed.
pub fn apply_sync_skill(
    source_root: &Path,
    target_root: &Path,
    name: &str,
    runtime: &str,
    writes: &mut Writes,
) -> Option<String> {
    let render = |buf: &[u8]| render_skill_bytes(buf, runtime);
    let source_dir = source_root.join(name);
    let source_stat = lstat_if_exists(&source_dir);
    if !source_stat.is_some_and(|s| !s.is_symlink && s.is_dir) {
        return Some(format!("source {name} is not a plain directory - skipped"));
    }
    let source_walk = walk_skill_tree(&source_dir, Some(&render));
    if let Some(b) = &source_walk.blocked {
        return Some(format!("source {name} contains a {} at {} - skipped", b.reason, b.path));
    }
    if detect_alias_collisions(&[name.to_string()], target_root).iter().any(|n| n == name) {
        return Some(format!("installed {name} shares one physical entry with a differently-named bee-* entry (case-insensitive alias) - skipped, never sync-then-delete"));
    }
    let target_dir = target_root.join(name);
    let mut target_stat = lstat_if_exists(&target_dir);
    if target_stat.is_some_and(|s| s.is_symlink) {
        return Some(format!("installed {name} is a symlink (plausibly a live checkout) - skipped, never written through or unlinked"));
    }
    let mut target_walk = Walk::default();
    if target_stat.is_some_and(|s| s.is_dir) {
        let walked = walk_skill_tree(&target_dir, None);
        if let Some(b) = &walked.blocked {
            return Some(format!("installed {name} contains a {} at {} - skipped, nothing inside it written or deleted", b.reason, b.path));
        }
        target_walk = walked;
    } else if target_stat.is_some() {
        // non-link type collision: remove the entry, write the source shape
        writes.remove_file(&target_dir);
        target_stat = None;
    }
    let _ = target_stat;
    if let Some((a, b)) = detect_nested_alias(&target_dir, &source_walk, &target_walk) {
        return Some(format!("installed {name} has nested entries {a} and {b} resolving to one physical entry (case-insensitive alias) - skipped, never sync-then-delete"));
    }
    if !writes.mkdir(&target_dir) {
        return None;
    }
    // Phase 1 — cleanup, deepest-first, BEFORE materializing anything
    // (review P1-3).
    let mut stale: Vec<(String, bool)> = Vec::new();
    for (rel, _) in &target_walk.files {
        if !source_walk.has_file(rel) {
            stale.push((rel.clone(), false));
        }
    }
    for rel in &target_walk.dirs {
        if !source_walk.dirs.contains(rel) {
            stale.push((rel.clone(), true));
        }
    }
    // JS: sort((a,b) => b.depth - a.depth) — a stable descending-depth sort.
    stale.sort_by(|a, b| {
        b.0.split('/').count().cmp(&a.0.split('/').count())
    });
    for (rel, recursive) in stale {
        let p = join_rel(&target_dir, &rel);
        if recursive {
            writes.remove_tree(&p);
        } else {
            writes.remove_file(&p);
        }
    }
    // Phase 2 — materialize the source shape onto the cleaned target.
    for rel in &source_walk.dirs {
        writes.mkdir(&join_rel(&target_dir, rel));
    }
    for (rel, hash) in &source_walk.files {
        if target_walk.file_hash(rel) == Some(hash.as_str()) {
            continue; // already byte-identical
        }
        let source = join_rel(&source_dir, rel);
        match std::fs::read(&source) {
            Ok(raw) => {
                let dest = join_rel(&target_dir, rel);
                writes.check(&dest, write_file_atomic_random(&dest, &render(&raw)))
            }
            Err(e) => {
                let named = format!("cannot read {}: {e}", source.display());
                writes.check::<()>(
                    &join_rel(&target_dir, rel),
                    Err(std::io::Error::new(e.kind(), named)),
                )
            }
        };
    }
    None
}

/// applyRemoveSkill (l. 1758).
pub fn apply_remove_skill(target_root: &Path, name: &str, writes: &mut Writes) -> Option<String> {
    if !name.starts_with("bee-") {
        return Some(format!("refusing to remove {name}: outside the bee-* namespace"));
    }
    let target_dir = target_root.join(name);
    let st = lstat_if_exists(&target_dir)?; // already gone
    if st.is_symlink {
        return Some(format!(
            "installed {name} is a symlink (plausibly a live checkout) - skipped, never unlinked"
        ));
    }
    if !st.is_dir {
        return Some(format!(
            "installed {name} is not a directory - outside the deletion domain, skipped"
        ));
    }
    if detect_alias_collisions(&[name.to_string()], target_root).iter().any(|n| n == name) {
        return Some(format!("installed {name} shares one physical entry with a differently-named bee-* entry (case-insensitive alias) - skipped, never sync-then-delete"));
    }
    let walked = walk_skill_tree(&target_dir, None);
    if let Some(b) = &walked.blocked {
        return Some(format!(
            "installed {name} contains a {} at {} - skipped, nothing deleted",
            b.reason, b.path
        ));
    }
    writes.remove_tree(&target_dir);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, body: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn only(src: &Path) -> SkillSources {
        SkillSources { skills_root: src.to_path_buf(), ..Default::default() }
    }

    #[test]
    fn fresh_target_plans_one_sync_per_source_skill() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(&src.join("bee-hive").join("SKILL.md"), "hi");
        write(&src.join("bee-planning").join("SKILL.md"), "plan");
        write(&src.join("not-bee").join("SKILL.md"), "no");
        let target = dir.path().join("target");
        std::fs::create_dir_all(&target).unwrap();

        let items = compute_skill_items(&only(&src), &target, "claude");
        let actions: Vec<&str> = items.iter().map(|i| i["action"].as_str().unwrap()).collect();
        assert_eq!(actions, vec!["sync_skill", "sync_skill"]);
        assert_eq!(items[0]["skill"], "bee-hive");
        assert_eq!(items[0]["scope"], "installed");
        assert_eq!(items[1]["skill"], "bee-planning");
    }

    fn design_sources(dir: &Path, packs: &[&str]) -> SkillSources {
        let src = dir.join("skills");
        let design = dir.join("design");
        write(&src.join("bee-hive").join("SKILL.md"), "hi");
        for name in ["bee-design", "bee-design-charts", "bee-design-motion", "bee-design-web"] {
            write(&design.join(name).join("SKILL.md"), name);
        }
        SkillSources {
            skills_root: src,
            design_root: design,
            design_packs: packs.iter().map(|p| p.to_string()).collect(),
            without_principles: false,
        }
    }

    fn planned(items: &[Value]) -> Vec<(String, String)> {
        items
            .iter()
            .map(|i| (i["action"].as_str().unwrap().to_string(), i["skill"].as_str().unwrap().to_string()))
            .collect()
    }

    fn pair(action: &str, skill: &str) -> (String, String) {
        (action.to_string(), skill.to_string())
    }

    #[test]
    fn a_design_pick_plans_the_core_and_each_picked_pack_from_the_design_root() {
        let dir = tempfile::tempdir().unwrap();
        let sources = design_sources(dir.path(), &["web", "charts"]);
        let target = dir.path().join("target");
        std::fs::create_dir_all(&target).unwrap();

        let items = compute_skill_items(&sources, &target, "claude");
        assert_eq!(
            planned(&items),
            vec![
                pair("sync_skill", "bee-hive"),
                pair("sync_skill", "bee-design"),
                pair("sync_skill", "bee-design-charts"),
                pair("sync_skill", "bee-design-web"),
            ]
        );
        assert_eq!(items[0]["source"], json!(dir.path().join("skills").to_string_lossy()));
        for i in &items[1..] {
            assert_eq!(i["source"], json!(dir.path().join("design").to_string_lossy()), "{i}");
        }
    }

    #[test]
    fn a_dropped_pack_is_pruned_and_a_non_bee_skill_is_untouchable() {
        let dir = tempfile::tempdir().unwrap();
        let sources = design_sources(dir.path(), &["web"]);
        let target = dir.path().join("target");
        write(&target.join("bee-hive").join("SKILL.md"), "hi");
        write(&target.join("bee-design").join("SKILL.md"), "bee-design");
        write(&target.join("bee-design-web").join("SKILL.md"), "bee-design-web");
        write(&target.join("bee-design-charts").join("SKILL.md"), "bee-design-charts");
        write(&target.join("my-design").join("SKILL.md"), "mine");

        assert_eq!(
            planned(&compute_skill_items(&sources, &target, "claude")),
            vec![pair("remove_skill", "bee-design-charts")]
        );
    }

    #[test]
    fn no_pick_plans_no_design_skill_and_prunes_every_design_dir() {
        let dir = tempfile::tempdir().unwrap();
        let sources = design_sources(dir.path(), &[]);
        let fresh = dir.path().join("fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        assert_eq!(
            planned(&compute_skill_items(&sources, &fresh, "claude")),
            vec![pair("sync_skill", "bee-hive")]
        );

        let target = dir.path().join("target");
        write(&target.join("bee-hive").join("SKILL.md"), "hi");
        write(&target.join("bee-design").join("SKILL.md"), "bee-design");
        write(&target.join("bee-design-web").join("SKILL.md"), "bee-design-web");
        assert_eq!(
            planned(&compute_skill_items(&sources, &target, "claude")),
            vec![pair("remove_skill", "bee-design"), pair("remove_skill", "bee-design-web")]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_design_only_sync_refuses_a_skill_home_outside_the_repo() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::from_plugin_root(dir.path().join("src"));
        write(&engine.design_root.join("bee-design").join("SKILL.md"), "bee-design");
        let repo = dir.path().join("repo");
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(repo.join(".claude")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, repo.join(".claude").join("skills")).unwrap();
        let sync = compute_design_sync(&engine, &repo, &["web".to_string()], false);
        let kind = |k: &str| sync.targets.iter().find(|t| t.kind == k).unwrap();
        assert!(kind("repo-claude").blocked.is_some());
        assert!(kind("repo-claude").items.is_empty());
        assert_eq!(planned(&kind("repo-agents").items), vec![pair("sync_skill", "bee-design")]);
        assert!(sync.blocked.is_none());
    }

    #[test]
    fn the_shipped_design_root_holds_the_core_and_one_dir_per_pack() {
        let design = repo_root().join("packages").join("bee").join("design");
        let shipped: Vec<String> = list_bee_skill_entries(&design)
            .into_iter()
            .filter(|e| e.is_dir && !e.is_symlink)
            .map(|e| e.name)
            .collect();
        assert_eq!(
            shipped,
            vec![
                "bee-design",
                "bee-design-apple",
                "bee-design-charts",
                "bee-design-figma",
                "bee-design-motion",
                "bee-design-web",
            ]
        );
        let mut from_packs: Vec<String> = super::super::templates::DESIGN_PACKS
            .iter()
            .map(|p| format!("bee-design-{p}"))
            .collect();
        from_packs.push("bee-design".to_string());
        from_packs.sort();
        assert_eq!(from_packs, shipped);
    }

    fn contract_entries(path: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut entries = Vec::new();
        let mut not_for_host = false;
        for line in text.lines() {
            if line.starts_with("## ") {
                not_for_host = line == "## Not for host work";
                if let Some(cmd) = line.strip_prefix("## ui ") {
                    entries.push(cmd.trim().to_string());
                }
            } else if let Some(rest) = line.strip_prefix("- `ui ").filter(|_| not_for_host) {
                if let Some((cmd, _)) = rest.split_once('`') {
                    entries.push(cmd.trim().to_string());
                }
            }
        }
        entries
    }

    fn is_ui_word(token: &str) -> bool {
        let mut chars = token.chars();
        chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }

    fn uncovered_ui_mentions(text: &str, entries: &[String]) -> Vec<String> {
        let mut uncovered = Vec::new();
        for (at, _) in text.match_indices("`ui ") {
            let span = text[at + 4..].split('`').next().unwrap_or("");
            let mut tokens = span.split_whitespace();
            let Some(first) = tokens.next().filter(|t| is_ui_word(t)) else { continue };
            let second = tokens.next().filter(|t| is_ui_word(t));
            let group = format!("{first} ");
            let covered = entries.iter().any(|e| e == first)
                || match second {
                    Some(second) => entries.iter().any(|e| *e == format!("{first} {second}")),
                    None => entries.iter().any(|e| e.starts_with(&group)),
                };
            if !covered {
                uncovered.push(second.map_or(first.to_string(), |s| format!("{first} {s}")));
            }
        }
        uncovered
    }

    fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                markdown_files(&path, out);
            } else if path.extension().is_some_and(|x| x == "md") {
                out.push(path);
            }
        }
    }

    #[test]
    fn the_shipped_design_packs_name_only_ui_commands_their_contracts_list() {
        let design = repo_root().join("packages").join("bee").join("design");
        let core = contract_entries(&design.join("bee-design").join("references").join("contract.md"));
        assert!(core.iter().any(|e| e == "gate"), "core contract lists no ui gate");
        let mut failures = Vec::new();
        for pack in list_bee_skill_entries(&design)
            .into_iter()
            .filter(|e| e.is_dir && e.name.starts_with("bee-design-"))
        {
            let root = design.join(&pack.name);
            let mut entries = core.clone();
            entries.extend(contract_entries(&root.join("references").join("contract.md")));
            let mut files = Vec::new();
            markdown_files(&root, &mut files);
            for file in files {
                let text = std::fs::read_to_string(&file).unwrap();
                for cmd in uncovered_ui_mentions(&text, &entries) {
                    let rel = crate::path_identity::strip_root_lexical(&file, &root).unwrap().display();
                    failures.push(format!("{}: {rel}: ui {cmd}", pack.name));
                }
            }
        }
        failures.dedup();
        assert!(failures.is_empty(), "pack ui commands in no contract:\n{}", failures.join("\n"));
    }

    #[test]
    fn a_shipped_design_contract_check_covers_groups_leaves_and_not_for_host_bullets() {
        let dir = tempfile::tempdir().unwrap();
        let contract = dir.path().join("contract.md");
        write(
            &contract,
            "# Generated command contract\n\n## ui chart lint\n\nUsage: `ui chart lint <f>`\n\n## ui schema\n\n## Not for host work\n\n- `ui gflow i2v` — paid\n",
        );
        let entries = contract_entries(&contract);
        assert_eq!(entries, vec!["chart lint", "schema", "gflow i2v"]);
        let text = "`ui chart lint x.html` `ui chart` `ui schema --json` `ui gflow i2v` `ui <command>` `ui chart render` `ui flow lint` `ui gflow`";
        assert_eq!(uncovered_ui_mentions(text, &entries), vec!["chart render", "flow lint"]);
    }

    #[test]
    fn identical_target_plans_nothing_and_drift_replans() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(&src.join("bee-hive").join("SKILL.md"), "hi");
        let target = dir.path().join("target");
        write(&target.join("bee-hive").join("SKILL.md"), "hi");
        assert!(compute_skill_items(&only(&src), &target, "claude").is_empty());

        write(&target.join("bee-hive").join("SKILL.md"), "drifted");
        let items = compute_skill_items(&only(&src), &target, "claude");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["action"], "sync_skill");
    }

    #[test]
    fn foreign_bee_skill_in_target_is_removed_but_non_bee_is_untouchable() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(&src.join("bee-hive").join("SKILL.md"), "hi");
        let target = dir.path().join("target");
        write(&target.join("bee-hive").join("SKILL.md"), "hi");
        write(&target.join("bee-legacy").join("SKILL.md"), "old");
        write(&target.join("my-own-skill").join("SKILL.md"), "mine");

        let items = compute_skill_items(&only(&src), &target, "claude");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["action"], "remove_skill");
        assert_eq!(items[0]["skill"], "bee-legacy");
    }

    #[test]
    fn apply_sync_mirrors_and_prunes_then_is_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(&src.join("bee-hive").join("SKILL.md"), "hi");
        write(&src.join("bee-hive").join("references").join("a.md"), "A");
        let target = dir.path().join("target");
        write(&target.join("bee-hive").join("stale.md"), "junk");
        write(&target.join("bee-hive").join("old").join("deep.md"), "junk");

        assert_eq!(apply_sync_skill(&src, &target, "bee-hive", "claude", &mut Writes::default()), None);
        assert_eq!(
            std::fs::read_to_string(target.join("bee-hive").join("SKILL.md")).unwrap(),
            "hi"
        );
        assert_eq!(
            std::fs::read_to_string(target.join("bee-hive").join("references").join("a.md")).unwrap(),
            "A"
        );
        assert!(!target.join("bee-hive").join("stale.md").exists());
        assert!(!target.join("bee-hive").join("old").exists());
        // Idempotent: a second apply plans nothing.
        assert!(compute_skill_items(&only(&src), &target, "claude").is_empty());
        assert_eq!(apply_sync_skill(&src, &target, "bee-hive", "claude", &mut Writes::default()), None);
        assert!(compute_skill_items(&only(&src), &target, "claude").is_empty());
    }

    #[test]
    fn remove_skill_refuses_outside_the_bee_namespace() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        write(&target.join("mine").join("x.md"), "x");
        let blocked = apply_remove_skill(&target, "mine", &mut Writes::default()).unwrap();
        assert!(blocked.contains("outside the bee-* namespace"));
        assert!(target.join("mine").exists());
    }

    #[test]
    fn codex_target_renders_the_codex_arm() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(
            &src.join("bee-hive").join("SKILL.md"),
            "x\n<!-- bee:only claude -->\nC\n<!-- bee:end -->\n<!-- bee:only codex -->\nK\n<!-- bee:end -->\n",
        );
        let target = dir.path().join("agents");
        assert_eq!(apply_sync_skill(&src, &target, "bee-hive", "codex", &mut Writes::default()), None);
        assert_eq!(
            std::fs::read_to_string(target.join("bee-hive").join("SKILL.md")).unwrap(),
            "x\nK\n"
        );
        // And the drift check agrees (no perpetual re-sync).
        assert!(compute_skill_items(&only(&src), &target, "codex").is_empty());
        // The claude render differs, so a claude-runtime compare shows drift.
        assert_eq!(compute_skill_items(&only(&src), &target, "claude").len(), 1);
    }

    /// D1 (opencode-support oc-4): the ONBOARDING SYNC PATH's per-target
    /// writer was already generic on `runtime` (proven above for "codex");
    /// this pins that "opencode" is a real third arm, not just an
    /// unvalidated string that happened to fall through.
    #[test]
    fn opencode_target_renders_the_opencode_arm() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("skills");
        write(
            &src.join("bee-hive").join("SKILL.md"),
            "x\n<!-- bee:only claude -->\nC\n<!-- bee:end -->\n<!-- bee:only opencode -->\nO\n<!-- bee:end -->\n",
        );
        let target = dir.path().join("opencode-skills");
        assert_eq!(apply_sync_skill(&src, &target, "bee-hive", "opencode", &mut Writes::default()), None);
        assert_eq!(
            std::fs::read_to_string(target.join("bee-hive").join("SKILL.md")).unwrap(),
            "x\nO\n"
        );
        assert!(compute_skill_items(&only(&src), &target, "opencode").is_empty());
        // Neither claude nor codex would have rendered the opencode-only
        // block, so a runtime-mismatched compare still shows drift.
        assert_eq!(compute_skill_items(&only(&src), &target, "claude").len(), 1);
        assert_eq!(compute_skill_items(&only(&src), &target, "codex").len(), 1);
    }

    #[test]
    fn host_lib_downgrade_guard_states() {
        let older = VersionState::Resolved("1.0.0".into());
        let newer = VersionState::Resolved("2.0.0".into());
        assert!(host_lib_downgrade_block(&newer, &VersionState::Absent).is_none());
        assert!(host_lib_downgrade_block(&newer, &older).is_none());
        let b = host_lib_downgrade_block(&older, &newer).unwrap();
        assert!(b.forceable);
        assert!(b.reason.contains("is older than the installed bee"));
        let b = host_lib_downgrade_block(&older, &VersionState::Unknown).unwrap();
        assert!(!b.forceable);
        assert!(b.reason.contains("never forceable"));
    }

    #[test]
    fn aggregate_names_every_blocked_target() {
        let mk = |kind: &str, reason: &str, forceable: bool| SkillTarget {
            kind: kind.into(),
            target_root: PathBuf::from("x"),
            mode: None,
            versions: Some(unknown_versions_triple()),
            blocked: Some(TargetBlocked {
                status: "blocked_downgrade".into(),
                reason: reason.into(),
                forceable,
            }),
            items: vec![],
            unmarked: None,
            kept: Vec::new(),
            withheld: Vec::new(),
        };
        let agg = aggregate_skill_blocked(&[mk("repo-claude", "r1", true), mk("repo-agents", "r2", false)])
            .unwrap();
        assert_eq!(agg.reason, "[repo-claude] r1; [repo-agents] r2");
        assert!(!agg.forceable, "one non-forceable target makes the aggregate non-forceable");
    }

    // ── the real .opencode/skills/ projection (oc-4) ────────────────────────
    //
    // Mirrors devtools::skill_trees's committed-tree pin: re-render the
    // canonical skills/ source for "opencode" and byte-compare against the
    // tree this cell committed, catching future drift the same way that
    // pipeline's own pin catches drift in `.claude-plugin/`/`.codex-plugin/`.

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("..").join("..")
    }

    fn opencode_sources(root: &Path) -> SkillSources {
        let packs: Vec<String> = std::fs::read_to_string(root.join(".bee").join("config.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|cfg| cfg.pointer("/design/packs").and_then(|v| v.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        SkillSources {
            skills_root: root.join("skills"),
            design_root: root.join("packages").join("bee").join("design"),
            design_packs: packs,
            without_principles: false,
        }
    }

    fn opencode_sidecar_bytes(sources: &SkillSources) -> Vec<u8> {
        let digests = |root: &Path| super::super::render::source_skill_digest_entries(root, "opencode");
        let mut entries = digests(&sources.skills_root);
        entries.extend(digests(&sources.design_root).into_iter().filter(|(name, _)| sources.picks(name)));
        let sidecar = super::super::render::build_render_sidecar("opencode", &entries);
        format!("{}\n", crate::jsjson::stringify_pretty(&sidecar)).into_bytes()
    }

    /// Regen entry point for `.opencode/skills/` (oc-4, S2). `bee onboard
    /// --apply` (oc-13, S5: `REPO_SKILL_TARGETS`'s `repo-opencode` entry) now
    /// drives this same runtime-agnostic writer for real host repos,
    /// including this checkout itself — running it from inside a bee source
    /// checkout is the ordinary regen path. This test remains as the
    /// lower-ceremony one-liner for regenerating the COMMITTED tree below
    /// without going through the full CLI plan/apply cycle. `#[ignore]`d
    /// because it writes the REAL checkout: run explicitly with `cargo test
    /// --manifest-path packages/bee-rs/Cargo.toml
    /// onboard::skills::tests::regen_opencode_skills_tree -- --ignored`
    /// whenever the canonical `skills/` source changes.
    #[test]
    #[ignore]
    fn regen_opencode_skills_tree() {
        let root = repo_root();
        let source_root = root.join("skills");
        assert!(source_root.is_dir(), "not a bee source checkout");
        let target_root = root.join(".opencode").join("skills");
        std::fs::create_dir_all(&target_root).unwrap();
        for entry in list_bee_skill_entries(&source_root) {
            if entry.is_symlink || !entry.is_dir {
                continue;
            }
            let skipped = apply_sync_skill(&source_root, &target_root, &entry.name, "opencode", &mut Writes::default());
            assert_eq!(skipped, None, "opencode sync skipped {}: {skipped:?}", entry.name);
        }
        super::super::util::write_file_atomic(
            &target_root.join(super::super::templates::RENDER_SIDECAR),
            &opencode_sidecar_bytes(&opencode_sources(&root)),
        )
        .unwrap();
        // oc-13: real `bee onboard --apply` also stamps SKILLS_VERSION_STAMP
        // (apply.rs's "D9/D7 provenance stamps" section) — without it, the
        // three-version preflight cannot resolve `installed_skills` for this
        // target and blocks EVERY future `--apply` against this checkout
        // with "version unresolvable ... refusing (never forceable)". The
        // interim regen path skipped it; a real onboard apply never would.
        let engine = super::super::source::Engine::from_plugin_root(root.clone());
        let version = super::super::source::read_source_release_identity(&engine).version;
        let payload = serde_json::json!({
            "version": version.as_ref().map(|v| serde_json::json!(v)).unwrap_or(serde_json::Value::Null)
        });
        super::super::util::write_file_atomic(
            &target_root.join(super::super::templates::SKILLS_VERSION_STAMP),
            format!("{}\n", crate::jsjson::stringify_pretty(&payload)).as_bytes(),
        )
        .unwrap();
    }

    /// THE PIN: re-renders skills/ for "opencode" and byte-compares against
    /// the committed `.opencode/skills/` tree.
    #[test]
    fn opencode_projection_matches_the_committed_tree() {
        let root = repo_root();
        let source_root = root.join("skills");
        if !source_root.is_dir() {
            return; // not a source checkout
        }
        let target_root = root.join(".opencode").join("skills");
        assert!(
            target_root.is_dir(),
            ".opencode/skills/ must exist — run `regen_opencode_skills_tree` (see its doc comment)"
        );
        let sources = opencode_sources(&root);
        let drift = compute_skill_items(&sources, &target_root, "opencode");
        assert!(
            drift.is_empty(),
            ".opencode/skills/ has drifted from skills/ and the configured design packs — re-run the opencode regen: {drift:?}"
        );
        let committed_sidecar =
            std::fs::read(target_root.join(super::super::templates::RENDER_SIDECAR)).expect("sidecar");
        assert_eq!(
            committed_sidecar,
            opencode_sidecar_bytes(&sources),
            "opencode sidecar drifted"
        );
    }

    // ── the skills-version stamp trap (compounding-batch cmp-2) ─────────────
    //
    // A rendered skills root that EXISTS without `SKILLS_VERSION_STAMP` puts
    // every future `bee onboard --apply` against it into `blocked_downgrade`
    // (the three-version preflight above, ~l. 420-458: `installed_skills`
    // cannot resolve without either the stamp or a readable `bee-hive/
    // templates/lib/state.mjs`, and an unresolvable version blocks with
    // "refusing (never forceable)"). Before this test, the only place that
    // even NAMED the trap was a comment inside `regen_opencode_skills_tree`
    // above's `#[ignore]`d body (oc-13) — nothing asserted it, for that
    // target or the other two. This test is NOT `#[ignore]`d: it checks
    // every `REPO_SKILL_TARGETS` root present in THIS checkout at once,
    // never a hand-picked one.

    /// For every `REPO_SKILL_TARGETS` root present in this checkout (all
    /// three are git-tracked here, so a normal clone carries all three), its
    /// rendered tree must carry `SKILLS_VERSION_STAMP`. A root that has
    /// never been rendered anywhere (a fresh, pre-onboard host repo) is
    /// skipped — there is no tree to trap yet — but this checkout's own
    /// three roots are exactly the case the trap bites, so `present == 0`
    /// here means the derivation itself broke, not a legitimately empty run.
    #[test]
    fn every_present_repo_skill_target_carries_its_version_stamp() {
        let root = repo_root();
        let mut missing: Vec<String> = Vec::new();
        let mut present = 0usize;
        for (kind, segments) in super::super::templates::REPO_SKILL_TARGETS {
            let mut target_root = root.clone();
            for seg in *segments {
                target_root = target_root.join(seg);
            }
            if !target_root.is_dir() {
                continue; // never rendered here — nothing to trap
            }
            present += 1;
            let stamp = target_root.join(super::super::templates::SKILLS_VERSION_STAMP);
            if !stamp.is_file() {
                missing.push(format!("{kind} ({})", target_root.display()));
            }
        }
        assert!(
            present > 0,
            "expected at least one REPO_SKILL_TARGETS root ({:?}) to exist under {} — the \
             derivation likely broke, or this is not a source checkout",
            super::super::templates::REPO_SKILL_TARGETS,
            root.display()
        );
        assert!(
            missing.is_empty(),
            "REPO_SKILL_TARGETS root(s) present without their version stamp \
             ({}) — every future `bee onboard --apply` against them blocks with \
             blocked_downgrade, never forceable (skills.rs's three-version preflight, ~l. 420-458): {}",
            super::super::templates::SKILLS_VERSION_STAMP,
            missing.join(", ")
        );
    }
}
